//! The signed finding stream (client side).
//!
//! The scanner sends a batch on every pass, even when it found nothing:
//! an empty batch is the proof that the scanner is alive and running.
//! Each batch carries:
//!
//! * a sequence number and the SHA-256 of the previous batch body (hash
//!   chain), so batches cannot be dropped, reordered or replayed unnoticed;
//! * the latest server nonce (from the heartbeat challenge), so batches
//!   cannot be produced ahead of time or copied from another session;
//! * the client's monotonic milliseconds since the stream started and the
//!   number of completed scan passes, so the server notices a client that
//!   is frozen (suspended process) or whose scanner thread was stopped
//!   while the rest of the game keeps answering heartbeats.
//!
//! Batches are signed with a stream key generated for the session. The
//! [`StreamHello`] announces it, signed by the key itself and bound to the
//! session id; the game sends it next to its first heartbeat.

use crate::finding::Finding;
use crate::hex;
use ed25519_dalek::{Signer, SigningKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::Instant;

/// Most findings in one batch; the rest is counted in `dropped`.
pub const MAX_FINDINGS: usize = 128;
pub(crate) const HELLO_CONTEXT: &[u8] = b"valkyr-scan-hello-v1\0";
pub(crate) const BATCH_CONTEXT: &[u8] = b"valkyr-scan-batch-v1\0";

/// Announces the stream key for a session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamHello {
    /// Session id from the heartbeat protocol.
    pub session_id: String,
    /// Ed25519 public key of the stream (hex).
    pub stream_key: String,
    /// Version of the signature pack in use (0 when none).
    pub pack_version: u64,
    /// SHA-256 of the signature pack in use (hex, zeros when none).
    pub pack_digest: String,
    /// Scanner crate version.
    pub scanner: String,
    /// Signature by the stream key (hex).
    pub sig: String,
}

impl StreamHello {
    pub(crate) fn signing_bytes(&self) -> Vec<u8> {
        let mut m = HELLO_CONTEXT.to_vec();
        for part in [
            &self.session_id,
            &self.stream_key,
            &self.pack_digest,
            &self.scanner,
        ] {
            m.extend_from_slice(&(part.len() as u32).to_le_bytes());
            m.extend_from_slice(part.as_bytes());
        }
        m.extend_from_slice(&self.pack_version.to_le_bytes());
        m
    }
}

/// The signed content of one batch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BatchBody {
    /// Session id.
    pub session_id: String,
    /// Sequence number, starting at 0.
    pub seq: u64,
    /// SHA-256 of the previous batch body (hex, zeros for the first).
    pub prev: String,
    /// Latest server nonce seen (hex, zeros before the first challenge).
    pub nonce: String,
    /// Client monotonic milliseconds since the stream started.
    pub client_ms: u64,
    /// Completed scan passes since the stream started.
    pub passes: u64,
    /// Signature pack version in use.
    pub pack_version: u64,
    /// Findings over [`MAX_FINDINGS`] that were left out.
    pub dropped: u32,
    /// The findings.
    pub findings: Vec<Finding>,
}

/// A batch on the wire: the exact body bytes and their signature.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope {
    /// JSON of a [`BatchBody`]. Signed as is, never re-serialized.
    pub body: String,
    /// Ed25519 signature (hex) over the context string and `body`.
    pub sig: String,
}

/// Client side of the stream.
pub struct FindingStream {
    key: SigningKey,
    session_id: String,
    seq: u64,
    prev: [u8; 32],
    nonce: [u8; 32],
    started: Instant,
    pack_version: u64,
}

impl FindingStream {
    /// A stream with a fresh random key.
    pub fn new(session_id: &str) -> Result<Self, getrandom::Error> {
        let mut seed = [0u8; 32];
        getrandom::getrandom(&mut seed)?;
        Ok(Self::from_seed(seed, session_id))
    }

    /// A stream with a key derived from `seed` (tests).
    pub fn from_seed(seed: [u8; 32], session_id: &str) -> Self {
        FindingStream {
            key: SigningKey::from_bytes(&seed),
            session_id: session_id.into(),
            seq: 0,
            prev: [0; 32],
            nonce: [0; 32],
            started: Instant::now(),
            pack_version: 0,
        }
    }

    /// The hello to send once, next to the first heartbeat.
    pub fn hello(&mut self, pack_version: u64, pack_digest: [u8; 32]) -> StreamHello {
        self.pack_version = pack_version;
        let mut h = StreamHello {
            session_id: self.session_id.clone(),
            stream_key: hex::encode(self.key.verifying_key().as_bytes()),
            pack_version,
            pack_digest: hex::encode(&pack_digest),
            scanner: env!("CARGO_PKG_VERSION").into(),
            sig: String::new(),
        };
        h.sig = hex::encode(&self.key.sign(&h.signing_bytes()).to_bytes());
        h
    }

    /// Records the nonce of the latest server challenge (hex, 32 bytes).
    /// Returns false when it is not valid hex.
    pub fn on_challenge(&mut self, nonce_hex: &str) -> bool {
        match hex::decode::<32>(nonce_hex) {
            Some(n) => {
                self.nonce = n;
                true
            }
            None => false,
        }
    }

    /// Updates the pack version after a pack update.
    pub fn set_pack_version(&mut self, v: u64) {
        self.pack_version = v;
    }

    /// Next sequence number.
    pub fn seq(&self) -> u64 {
        self.seq
    }

    /// Seals a batch, timestamped with the stream's monotonic clock.
    pub fn seal(&mut self, findings: Vec<Finding>, passes: u64) -> Envelope {
        let ms = self.started.elapsed().as_millis() as u64;
        self.seal_at(findings, passes, ms)
    }

    /// Seals a batch with an explicit client time (tests and replays).
    pub fn seal_at(&mut self, mut findings: Vec<Finding>, passes: u64, client_ms: u64) -> Envelope {
        let dropped = findings.len().saturating_sub(MAX_FINDINGS) as u32;
        findings.truncate(MAX_FINDINGS);
        let body = BatchBody {
            session_id: self.session_id.clone(),
            seq: self.seq,
            prev: hex::encode(&self.prev),
            nonce: hex::encode(&self.nonce),
            client_ms,
            passes,
            pack_version: self.pack_version,
            dropped,
            findings,
        };
        let body = serde_json::to_string(&body).expect("batch serializes");
        let mut msg = BATCH_CONTEXT.to_vec();
        msg.extend_from_slice(body.as_bytes());
        let sig = hex::encode(&self.key.sign(&msg).to_bytes());
        self.prev = Sha256::digest(body.as_bytes()).into();
        self.seq += 1;
        Envelope { body, sig }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Signal;

    #[test]
    fn batches_chain_and_truncate() {
        let mut s = FindingStream::from_seed([3; 32], "sess");
        assert!(s.on_challenge(&"11".repeat(32)));
        assert!(!s.on_challenge("zz"));
        let a = s.seal_at(vec![], 1, 10);
        let b = s.seal_at(
            vec![Finding::new(Signal::KnownTool); MAX_FINDINGS + 5],
            2,
            20,
        );
        let ab: BatchBody = serde_json::from_str(&a.body).unwrap();
        let bb: BatchBody = serde_json::from_str(&b.body).unwrap();
        assert_eq!((ab.seq, bb.seq), (0, 1));
        assert_eq!(ab.prev, "00".repeat(32));
        assert_eq!(bb.prev, hex::encode(&Sha256::digest(a.body.as_bytes())));
        assert_eq!(bb.nonce, "11".repeat(32));
        assert_eq!((bb.findings.len(), bb.dropped), (MAX_FINDINGS, 5));
    }
}
