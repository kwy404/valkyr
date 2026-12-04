//! Signed report batches: the only data that leaves a sensor.
//!
//! Layout (little endian):
//!
//! | Offset | Size | Field |
//! |---|---|---|
//! | 0 | 4 | magic `VKSB` |
//! | 4 | 2 | [`crate::PROTO_VERSION`] |
//! | 6 | 2 | record count `n` (at most [`MAX_RECORDS`]) |
//! | 8 | 16 | session nonce from [`crate::command::Session`] |
//! | 24 | 8 | batch sequence number, starts at 1 per session |
//! | 32 | 4 | events dropped since the previous batch |
//! | 36 | 4 | reserved, zero |
//! | 40 | 64 x n | records, see [`Record`] |
//! | 40 + 64n | 64 | Ed25519 signature over bytes `0 .. 40 + 64n` |
//!
//! The signing key is compiled into each studio's driver build and its
//! public key is pinned by the agent. See `docs/tier3-threat-model.md` for
//! what this does and does not prove.

use crate::command::Session;
use crate::event::{Event, EventKind};
use crate::{ProtoError, Reader, Writer, PROTO_VERSION};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};

/// Magic at the start of every batch.
pub const BATCH_MAGIC: [u8; 4] = *b"VKSB";
/// Header length.
pub const HEADER_LEN: usize = 40;
/// Encoded length of one [`Record`].
pub const RECORD_LEN: usize = 64;
/// Signature length.
pub const SIG_LEN: usize = 64;
/// Most records per batch.
pub const MAX_RECORDS: usize = 64;
/// Largest batch; the agent passes an output buffer of this size.
pub const MAX_BATCH_LEN: usize = HEADER_LEN + RECORD_LEN * MAX_RECORDS + SIG_LEN;

/// One record as it leaves the sensor: the event with its name replaced by
/// a salted hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record {
    /// What happened.
    pub kind: EventKind,
    /// Kind specific detail.
    pub detail: u8,
    /// Sensor clock.
    pub time: u64,
    /// Protected game process id.
    pub target_pid: u32,
    /// Acting process id.
    pub actor_pid: u32,
    /// Rights asked for.
    pub desired: u32,
    /// Rights removed.
    pub stripped: u32,
    /// `SHA-256(salt || UTF-16LE(lower case name))`, all zero when the
    /// event had no name.
    pub name_hash: [u8; 32],
}

/// Hashes a name the way the sensor does. ASCII letters are lower cased
/// so `CHEAT.EXE` and `cheat.exe` give the same hash within a session.
pub fn name_hash(salt: &[u8; 32], name: &[u16]) -> [u8; 32] {
    if name.is_empty() {
        return [0; 32];
    }
    let mut h = Sha256::new();
    h.update(salt);
    for &c in name {
        let c = if (u16::from(b'A')..=u16::from(b'Z')).contains(&c) {
            c + 32
        } else {
            c
        };
        h.update(c.to_le_bytes());
    }
    h.finalize().into()
}

impl Record {
    /// Converts an event, hashing its name with the session salt.
    pub fn from_event(e: &Event, salt: &[u8; 32]) -> Record {
        Record {
            kind: e.kind,
            detail: e.detail,
            time: e.time,
            target_pid: e.target_pid,
            actor_pid: e.actor_pid,
            desired: e.desired,
            stripped: e.stripped,
            name_hash: name_hash(salt, e.name()),
        }
    }

    fn encode(&self, w: &mut Writer<'_>) -> Result<(), ProtoError> {
        w.put(&[self.kind as u8, self.detail, 0, 0])?;
        w.put(&self.target_pid.to_le_bytes())?;
        w.put(&self.actor_pid.to_le_bytes())?;
        w.put(&self.desired.to_le_bytes())?;
        w.put(&self.stripped.to_le_bytes())?;
        w.put(&[0u8; 4])?;
        w.put(&self.time.to_le_bytes())?;
        w.put(&self.name_hash)
    }

    fn decode(r: &mut Reader<'_>) -> Result<Record, ProtoError> {
        let head = r.array::<4>()?;
        let kind = EventKind::from_u8(head[0]).ok_or(ProtoError::BadField)?;
        if head[2] != 0 || head[3] != 0 {
            return Err(ProtoError::BadField);
        }
        let target_pid = r.u32()?;
        let actor_pid = r.u32()?;
        let desired = r.u32()?;
        let stripped = r.u32()?;
        if r.u32()? != 0 {
            return Err(ProtoError::BadField);
        }
        Ok(Record {
            kind,
            detail: head[1],
            time: r.u64()?,
            target_pid,
            actor_pid,
            desired,
            stripped,
            name_hash: r.array()?,
        })
    }
}

/// Header fields of a verified batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatchHeader {
    /// Number of records.
    pub count: u16,
    /// Session nonce.
    pub nonce: [u8; 16],
    /// Sequence number.
    pub seq: u64,
    /// Events dropped before this batch.
    pub dropped: u32,
}

/// Builds signed batches on the sensor side. Holds the session and the
/// next sequence number; the signing key is passed per call so it can
/// live in a separate, read only section of the driver.
#[derive(Debug, Clone)]
pub struct BatchWriter {
    session: Session,
    next_seq: u64,
}

impl BatchWriter {
    /// Starts a session; the first batch gets sequence number 1.
    pub fn new(session: Session) -> Self {
        BatchWriter {
            session,
            next_seq: 1,
        }
    }

    /// The session this writer signs for.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Writes a batch with up to [`MAX_RECORDS`] events pulled from `next`
    /// into `out` and signs it. Returns the batch length. An empty batch
    /// (no events) is still valid and carries the drop count, which lets
    /// the agent prove the sensor is alive.
    pub fn write<F: FnMut() -> Option<Event>>(
        &mut self,
        key: &SigningKey,
        dropped: u32,
        mut next: F,
        out: &mut [u8],
    ) -> Result<usize, ProtoError> {
        if out.len() < HEADER_LEN + SIG_LEN {
            return Err(ProtoError::BufferTooSmall);
        }
        let room = ((out.len() - HEADER_LEN - SIG_LEN) / RECORD_LEN).min(MAX_RECORDS);
        let mut w = Writer::new(out);
        w.put(&BATCH_MAGIC)?;
        w.put(&PROTO_VERSION.to_le_bytes())?;
        w.put(&[0, 0])?; // count, patched below
        w.put(&self.session.nonce)?;
        w.put(&self.next_seq.to_le_bytes())?;
        w.put(&dropped.to_le_bytes())?;
        w.put(&[0u8; 4])?;
        let mut count = 0u16;
        while usize::from(count) < room {
            let Some(e) = next() else { break };
            Record::from_event(&e, &self.session.salt).encode(&mut w)?;
            count += 1;
        }
        let body_len = w.pos();
        out[6..8].copy_from_slice(&count.to_le_bytes());
        let sig = key.sign(&out[..body_len]);
        out[body_len..body_len + SIG_LEN].copy_from_slice(&sig.to_bytes());
        self.next_seq += 1;
        Ok(body_len + SIG_LEN)
    }
}

/// A batch whose signature, nonce and layout were checked.
#[derive(Debug, Clone, Copy)]
pub struct VerifiedBatch<'a> {
    /// Header fields.
    pub header: BatchHeader,
    records: &'a [u8],
}

impl<'a> VerifiedBatch<'a> {
    /// Iterates the records. Layout was validated in [`verify`], so
    /// decoding cannot fail here.
    pub fn records(&self) -> impl Iterator<Item = Record> + 'a {
        self.records
            .chunks_exact(RECORD_LEN)
            .filter_map(|c| Record::decode(&mut Reader::new(c)).ok())
    }
}

/// Verifies a batch against the pinned public key and the session nonce.
/// The caller tracks sequence numbers (they must strictly increase).
pub fn verify<'a>(
    buf: &'a [u8],
    pinned: &VerifyingKey,
    nonce: &[u8; 16],
) -> Result<VerifiedBatch<'a>, ProtoError> {
    if buf.len() < HEADER_LEN + SIG_LEN || buf.len() > MAX_BATCH_LEN {
        return Err(ProtoError::Truncated);
    }
    let body_len = buf.len() - SIG_LEN;
    let sig = Signature::from_bytes(
        buf[body_len..]
            .try_into()
            .map_err(|_| ProtoError::Truncated)?,
    );
    pinned
        .verify_strict(&buf[..body_len], &sig)
        .map_err(|_| ProtoError::BadSignature)?;
    let mut r = Reader::new(&buf[..body_len]);
    if r.array::<4>()? != BATCH_MAGIC || r.u16()? != PROTO_VERSION {
        return Err(ProtoError::BadHeader);
    }
    let count = r.u16()?;
    let got_nonce = r.array::<16>()?;
    let seq = r.u64()?;
    let dropped = r.u32()?;
    if r.u32()? != 0 || usize::from(count) > MAX_RECORDS || seq == 0 {
        return Err(ProtoError::BadField);
    }
    if &got_nonce != nonce {
        return Err(ProtoError::BadField);
    }
    let start = r.pos();
    let records = r.take(usize::from(count) * RECORD_LEN)?;
    for c in records.chunks_exact(RECORD_LEN) {
        Record::decode(&mut Reader::new(c))?;
    }
    r.finish()?;
    debug_assert_eq!(start, HEADER_LEN);
    Ok(VerifiedBatch {
        header: BatchHeader {
            count,
            nonce: got_nonce,
            seq,
            dropped,
        },
        records,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ring::Ring;

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[42; 32])
    }

    fn session() -> Session {
        Session {
            nonce: [1; 16],
            salt: [2; 32],
        }
    }

    fn filled(n: usize) -> Ring<128> {
        let mut r = Ring::new();
        for i in 0..n {
            let name: [u16; 5] = [
                b'C' as u16,
                b'h' as u16,
                b'e' as u16,
                b'a' as u16,
                b't' as u16,
            ];
            let mut e = Event::new(EventKind::HandleStripped, i as u64, 100, 200).with_name(&name);
            e.desired = 0x30;
            e.stripped = 0x30;
            r.push(e);
        }
        r
    }

    #[test]
    fn sign_and_verify_roundtrip() {
        let mut w = BatchWriter::new(session());
        let mut ring = filled(3);
        let mut buf = [0u8; MAX_BATCH_LEN];
        let n = w.write(&key(), 5, || ring.pop(), &mut buf).unwrap();
        assert_eq!(n, HEADER_LEN + 3 * RECORD_LEN + SIG_LEN);
        let v = verify(&buf[..n], &key().verifying_key(), &[1; 16]).unwrap();
        assert_eq!(v.header.count, 3);
        assert_eq!(v.header.seq, 1);
        assert_eq!(v.header.dropped, 5);
        let recs: [Record; 3] = {
            let mut it = v.records();
            [it.next().unwrap(), it.next().unwrap(), it.next().unwrap()]
        };
        assert_eq!(recs[2].time, 2);
        assert_eq!(recs[0].stripped, 0x30);
        let lower: [u16; 5] = [99, 104, 101, 97, 116];
        assert_eq!(recs[0].name_hash, name_hash(&[2; 32], &lower));
        let n2 = w.write(&key(), 0, || None, &mut buf).unwrap();
        assert_eq!(
            verify(&buf[..n2], &key().verifying_key(), &[1; 16])
                .unwrap()
                .header
                .seq,
            2
        );
    }

    #[test]
    fn batches_are_capped() {
        let mut w = BatchWriter::new(session());
        let mut ring = filled(100);
        let mut buf = [0u8; MAX_BATCH_LEN];
        let n = w.write(&key(), 0, || ring.pop(), &mut buf).unwrap();
        assert_eq!(n, MAX_BATCH_LEN);
        assert_eq!(ring.len(), 100 - MAX_RECORDS);
        let mut small = [0u8; HEADER_LEN + SIG_LEN + RECORD_LEN];
        let n = w.write(&key(), 0, || ring.pop(), &mut small).unwrap();
        assert_eq!(n, small.len());
        assert_eq!(
            w.write(&key(), 0, || None, &mut [0u8; 10]),
            Err(ProtoError::BufferTooSmall)
        );
    }

    #[test]
    fn tampering_wrong_key_and_wrong_session_fail() {
        let mut w = BatchWriter::new(session());
        let mut ring = filled(2);
        let mut buf = [0u8; MAX_BATCH_LEN];
        let n = w.write(&key(), 0, || ring.pop(), &mut buf).unwrap();
        let pk = key().verifying_key();
        for i in 0..n {
            let mut t = buf;
            t[i] ^= 1;
            assert!(verify(&t[..n], &pk, &[1; 16]).is_err(), "byte {i}");
        }
        let other = SigningKey::from_bytes(&[7; 32]).verifying_key();
        assert_eq!(
            verify(&buf[..n], &other, &[1; 16]).unwrap_err(),
            ProtoError::BadSignature
        );
        assert_eq!(
            verify(&buf[..n], &pk, &[9; 16]).unwrap_err(),
            ProtoError::BadField
        );
        assert!(verify(&buf[..n - 1], &pk, &[1; 16]).is_err());
        assert!(verify(&buf[..10], &pk, &[1; 16]).is_err());
    }

    #[test]
    fn empty_name_hashes_to_zero() {
        assert_eq!(name_hash(&[3; 32], &[]), [0; 32]);
        assert_ne!(name_hash(&[3; 32], &[97]), name_hash(&[4; 32], &[97]));
    }
}
