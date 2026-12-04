//! Client side session: key management, challenge handling and signed
//! heartbeats.

use crate::clock::wall_ms;
use crate::hex::{Hex32, Hex64};
use crate::protocol::{Challenge, Heartbeat, Hello, PROTOCOL_VERSION};
use crate::signals::Signals;
use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};
use std::fmt;
use std::time::Instant;

/// Static parameters of a client session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientConfig {
    /// SHA-256 of the game build.
    pub build_hash: Hex32,
    /// Root hash of the integrity manifest.
    pub manifest_root: Hex32,
    /// Rotate the signing key every this many heartbeats (0: never). A non
    /// zero `rotate_after` in a challenge takes precedence.
    pub rotate_every: u64,
}

/// Errors of [`ClientSession`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionError {
    /// No unanswered challenge: each challenge allows exactly one
    /// heartbeat.
    NoChallenge,
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionError::NoChallenge => f.write_str("no unanswered challenge"),
        }
    }
}

impl std::error::Error for SessionError {}

/// Client half of the heartbeat protocol.
pub struct ClientSession {
    key: SigningKey,
    config: ClientConfig,
    started: Instant,
    session_id: Option<String>,
    pending_nonce: Option<Hex32>,
    counter: u64,
    since_rotation: u64,
    rotate_limit: u64,
    rotations: u64,
}

impl fmt::Debug for ClientSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientSession")
            .field("public_key", &self.public_key())
            .field("session_id", &self.session_id)
            .field("counter", &self.counter)
            .finish_non_exhaustive()
    }
}

impl ClientSession {
    /// Creates a session with a key drawn from the OS random generator.
    pub fn new(config: ClientConfig) -> Result<Self, getrandom::Error> {
        let mut seed = [0u8; 32];
        getrandom::getrandom(&mut seed)?;
        Ok(Self::from_seed(seed, config))
    }

    /// Creates a session from a fixed 32 byte seed (tests, replays).
    pub fn from_seed(seed: [u8; 32], config: ClientConfig) -> Self {
        let rotate_limit = config.rotate_every;
        ClientSession {
            key: SigningKey::from_bytes(&seed),
            config,
            started: Instant::now(),
            session_id: None,
            pending_nonce: None,
            counter: 0,
            since_rotation: 0,
            rotate_limit,
            rotations: 0,
        }
    }

    /// Current public key.
    pub fn public_key(&self) -> Hex32 {
        Hex32(self.key.verifying_key().to_bytes())
    }

    /// The hello message to send first.
    pub fn hello(&self) -> Hello {
        Hello {
            client_key: self.public_key(),
            build_hash: self.config.build_hash,
            manifest_root: self.config.manifest_root,
            protocol: PROTOCOL_VERSION,
        }
    }

    /// Session id from the last challenge.
    pub fn session_id(&self) -> Option<&str> {
        self.session_id.as_deref()
    }

    /// Counter of the last heartbeat built (0 before the first).
    pub fn counter(&self) -> u64 {
        self.counter
    }

    /// Number of key rotations so far.
    pub fn rotations(&self) -> u64 {
        self.rotations
    }

    /// Updates the manifest root sent in later heartbeats (for example
    /// after a verified patch).
    pub fn set_manifest_root(&mut self, root: Hex32) {
        self.config.manifest_root = root;
    }

    /// Records a challenge; the next heartbeat answers it.
    pub fn handle_challenge(&mut self, c: &Challenge) {
        self.session_id = Some(c.session_id.clone());
        self.pending_nonce = Some(c.nonce);
        self.rotate_limit = if c.rotate_after > 0 {
            c.rotate_after
        } else {
            self.config.rotate_every
        };
    }

    /// Builds a signed heartbeat answering the pending challenge, using the
    /// current wall clock and the session monotonic clock.
    pub fn heartbeat(
        &mut self,
        signals: Signals,
        code_hash: Option<Hex32>,
    ) -> Result<Heartbeat, SessionError> {
        let mono = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.heartbeat_at(signals, code_hash, wall_ms(), mono)
    }

    /// Same as [`ClientSession::heartbeat`] with explicit clock values.
    pub fn heartbeat_at(
        &mut self,
        signals: Signals,
        code_hash: Option<Hex32>,
        client_time_ms: u64,
        monotonic_ms: u64,
    ) -> Result<Heartbeat, SessionError> {
        let nonce = self.pending_nonce.take().ok_or(SessionError::NoChallenge)?;
        let session_id = self.session_id.clone().ok_or(SessionError::NoChallenge)?;
        self.counter += 1;
        self.since_rotation += 1;
        let next = if self.rotate_limit > 0 && self.since_rotation >= self.rotate_limit {
            Some(self.next_signing_key())
        } else {
            None
        };
        let mut hb = Heartbeat {
            session_id,
            counter: self.counter,
            nonce,
            client_time_ms,
            monotonic_ms,
            build_hash: self.config.build_hash,
            manifest_root: self.config.manifest_root,
            code_hash,
            signals,
            next_key: next.as_ref().map(|k| Hex32(k.verifying_key().to_bytes())),
            signature: Hex64([0u8; 64]),
        };
        hb.signature = Hex64(self.key.sign(&hb.signing_digest()).to_bytes());
        if let Some(k) = next {
            self.key = k;
            self.since_rotation = 0;
            self.rotations += 1;
        }
        Ok(hb)
    }

    fn next_signing_key(&self) -> SigningKey {
        let mut seed = [0u8; 32];
        if getrandom::getrandom(&mut seed).is_err() {
            let mut h = Sha256::new();
            h.update(b"valkyr-rotate-v1");
            h.update(self.key.to_bytes());
            h.update(self.counter.to_be_bytes());
            h.update(crate::rng::entropy_u64().to_be_bytes());
            seed = h.finalize().into();
        }
        SigningKey::from_bytes(&seed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Problem, SessionVerifier, VerifierConfig};
    use crate::signals::Check;

    const BUILD: Hex32 = Hex32([0x11; 32]);
    const ROOT: Hex32 = Hex32([0x22; 32]);
    const T0: u64 = 1_700_000_000_000;

    fn client(rotate_every: u64) -> ClientSession {
        ClientSession::from_seed(
            [7u8; 32],
            ClientConfig {
                build_hash: BUILD,
                manifest_root: ROOT,
                rotate_every,
            },
        )
    }

    fn verifier(hello: &Hello, rotate_after: u64) -> SessionVerifier {
        let cfg = VerifierConfig {
            allowed_builds: vec![BUILD],
            expected_manifest_root: Some(ROOT),
            rotate_after,
            ..VerifierConfig::default()
        };
        SessionVerifier::with_session_id(hello, cfg, "s1".into(), T0).unwrap()
    }

    fn nonce(i: u64) -> [u8; 32] {
        let mut n = [0u8; 32];
        n[..8].copy_from_slice(&i.to_be_bytes());
        n[31] = 0xaa;
        n
    }

    /// One challenge + heartbeat round at `step` seconds after T0.
    fn round(c: &mut ClientSession, v: &mut SessionVerifier, step: u64) -> Heartbeat {
        let now = T0 + step * 1000;
        let ch = v.issue_challenge_with_nonce(now, nonce(step));
        c.handle_challenge(&ch);
        c.heartbeat_at(Signals::default(), None, now, step * 1000)
            .unwrap()
    }

    #[test]
    fn happy_path() {
        let mut c = client(0);
        let mut v = verifier(&c.hello(), 0);
        for step in 1..=5 {
            let hb = round(&mut c, &mut v, step);
            let r = v.verify(&hb, T0 + step * 1000 + 20);
            assert!(r.ok, "{:?}", r.problems);
            assert!(r.raised_signals.is_empty());
        }
        assert_eq!(v.last_counter(), 5);
        assert_eq!(c.counter(), 5);
        assert_eq!(c.session_id(), Some("s1"));
    }

    #[test]
    fn real_randomness_handshake() {
        let mut c = ClientSession::new(ClientConfig {
            build_hash: BUILD,
            manifest_root: ROOT,
            rotate_every: 0,
        })
        .unwrap();
        let mut v = SessionVerifier::new(&c.hello(), VerifierConfig::default(), wall_ms()).unwrap();
        let ch = v.issue_challenge(wall_ms()).unwrap();
        c.handle_challenge(&ch);
        let hb = c.heartbeat(Signals::default(), None).unwrap();
        let r = v.verify(&hb, wall_ms());
        assert!(r.ok, "{:?}", r.problems);
        assert_eq!(v.session_id().len(), 32);
    }

    #[test]
    fn one_heartbeat_per_challenge() {
        let mut c = client(0);
        assert_eq!(
            c.heartbeat(Signals::default(), None),
            Err(SessionError::NoChallenge)
        );
        let mut v = verifier(&c.hello(), 0);
        let _ = round(&mut c, &mut v, 1);
        assert_eq!(
            c.heartbeat(Signals::default(), None),
            Err(SessionError::NoChallenge)
        );
    }

    #[test]
    fn replayed_heartbeat_rejected() {
        let mut c = client(0);
        let mut v = verifier(&c.hello(), 0);
        let hb = round(&mut c, &mut v, 1);
        assert!(v.verify(&hb, T0 + 1000).ok);
        let r = v.verify(&hb, T0 + 2000);
        assert!(!r.ok);
        assert_eq!(
            r.problems,
            vec![Problem::ReplayedCounter { last: 1, got: 1 }]
        );
    }

    #[test]
    fn wrong_or_reused_nonce_rejected() {
        let mut c = client(0);
        let mut v = verifier(&c.hello(), 0);
        let _ = v.issue_challenge_with_nonce(T0, nonce(1));
        // Client answers a challenge the server never issued.
        let fake = Challenge {
            session_id: "s1".into(),
            nonce: Hex32([0x55; 32]),
            server_time_ms: T0,
            rotate_after: 0,
        };
        c.handle_challenge(&fake);
        let hb = c.heartbeat_at(Signals::default(), None, T0, 0).unwrap();
        let r = v.verify(&hb, T0 + 10);
        assert!(!r.ok);
        assert_eq!(r.problems, vec![Problem::UnknownNonce]);

        // A used nonce cannot be used again, even with a fresh counter.
        let hb2 = round(&mut c, &mut v, 2);
        assert!(v.verify(&hb2, T0 + 2000).ok);
        let reuse = Challenge {
            session_id: "s1".into(),
            nonce: hb2.nonce,
            server_time_ms: T0,
            rotate_after: 0,
        };
        c.handle_challenge(&reuse);
        let hb3 = c
            .heartbeat_at(Signals::default(), None, T0 + 3000, 3000)
            .unwrap();
        assert_eq!(
            v.verify(&hb3, T0 + 3000).problems,
            vec![Problem::UnknownNonce]
        );
    }

    #[test]
    fn tampered_heartbeat_rejected() {
        let mut c = client(0);
        let mut v = verifier(&c.hello(), 0);
        let mut hb = round(&mut c, &mut v, 1);
        hb.signals.debugger = Check::Detected;
        let r = v.verify(&hb, T0 + 1000);
        assert_eq!(r.problems, vec![Problem::BadSignature]);
        // Rejected heartbeat must not consume state: the honest one passes.
        hb.signals.debugger = Check::NotChecked;
        assert!(v.verify(&hb, T0 + 1000).ok);

        let mut hb2 = round(&mut c, &mut v, 2);
        hb2.signature.0[0] ^= 1;
        assert_eq!(
            v.verify(&hb2, T0 + 2000).problems,
            vec![Problem::BadSignature]
        );

        let mut hb3 = round(&mut c, &mut v, 3);
        hb3.session_id = "other".into();
        assert_eq!(
            v.verify(&hb3, T0 + 3000).problems,
            vec![Problem::WrongSession]
        );
    }

    #[test]
    fn signed_signals_are_reported() {
        let mut c = client(0);
        let mut v = verifier(&c.hello(), 0);
        let ch = v.issue_challenge_with_nonce(T0, nonce(1));
        c.handle_challenge(&ch);
        let signals = Signals {
            debugger: Check::Detected,
            hypervisor: Check::Detected,
            ..Signals::default()
        };
        let hb = c
            .heartbeat_at(signals, Some(Hex32([9; 32])), T0, 0)
            .unwrap();
        let r = v.verify(&hb, T0 + 5);
        assert!(r.ok);
        assert_eq!(r.raised_signals, vec!["debugger".to_string()]);
        assert_eq!(r.signals.hypervisor, Check::Detected);
    }

    #[test]
    fn key_rotation() {
        let mut c = client(0);
        let mut v = verifier(&c.hello(), 3);
        let first_key = c.public_key();
        for step in 1..=10 {
            let hb = round(&mut c, &mut v, step);
            assert_eq!(hb.next_key.is_some(), step % 3 == 0, "step {step}");
            let r = v.verify(&hb, T0 + step * 1000);
            assert!(r.ok, "step {step}: {:?}", r.problems);
            assert_eq!(v.current_key(), c.public_key());
        }
        assert_eq!(c.rotations(), 3);
        assert_ne!(c.public_key(), first_key);

        // A heartbeat signed with the retired key no longer verifies.
        let mut old = ClientSession::from_seed(
            [7u8; 32],
            ClientConfig {
                build_hash: BUILD,
                manifest_root: ROOT,
                rotate_every: 0,
            },
        );
        let ch = v.issue_challenge_with_nonce(T0 + 11_000, nonce(11));
        old.handle_challenge(&ch);
        old.counter = 99;
        let hb = old
            .heartbeat_at(Signals::default(), None, T0 + 11_000, 11_000)
            .unwrap();
        assert!(hb.verify_signature(&first_key));
        assert_eq!(
            v.verify(&hb, T0 + 11_000).problems,
            vec![Problem::BadSignature]
        );
    }

    #[test]
    fn rotation_overdue_and_bad_next_key() {
        let mut c = client(0);
        let mut v = verifier(&c.hello(), 2);
        // Client ignores the challenge requirement by forcing its own
        // limit after the challenge.
        for step in 1..=2 {
            let now = T0 + step * 1000;
            let ch = v.issue_challenge_with_nonce(now, nonce(step));
            c.handle_challenge(&ch);
            c.rotate_limit = 0;
            let hb = c
                .heartbeat_at(Signals::default(), None, now, step * 1000)
                .unwrap();
            assert!(v.verify(&hb, now).ok);
        }
        let ch = v.issue_challenge_with_nonce(T0 + 3000, nonce(3));
        c.handle_challenge(&ch);
        c.rotate_limit = 0;
        let hb = c
            .heartbeat_at(Signals::default(), None, T0 + 3000, 3000)
            .unwrap();
        assert_eq!(
            v.verify(&hb, T0 + 3000).problems,
            vec![Problem::RotationOverdue { used: 3, limit: 2 }]
        );
    }

    #[test]
    fn build_manifest_and_timing_problems() {
        let mut c = client(0);
        let mut v = verifier(&c.hello(), 0);
        let hb = round(&mut c, &mut v, 1);
        assert!(v.verify(&hb, T0 + 1000).ok);

        c.set_manifest_root(Hex32([0x33; 32]));
        let hb = round(&mut c, &mut v, 2);
        assert_eq!(
            v.verify(&hb, T0 + 2000).problems,
            vec![Problem::ManifestMismatch]
        );
        c.set_manifest_root(ROOT);

        // Late heartbeat.
        let hb = round(&mut c, &mut v, 3);
        let r = v.verify(&hb, T0 + 3000 + 40_000);
        assert!(r.problems.iter().any(|p| matches!(p, Problem::Late { .. })));

        // Wall clock jumps by an hour while monotonic advances 1 s.
        let now = T0 + 44_000;
        let ch = v.issue_challenge_with_nonce(now, nonce(44));
        c.handle_challenge(&ch);
        let hb = c
            .heartbeat_at(Signals::default(), None, now + 3_600_000, 4000)
            .unwrap();
        let r = v.verify(&hb, now);
        assert!(r
            .problems
            .iter()
            .any(|p| matches!(p, Problem::ClockJump { .. })));

        // Monotonic clock going back.
        let ch = v.issue_challenge_with_nonce(now + 1000, nonce(45));
        c.handle_challenge(&ch);
        let hb = c
            .heartbeat_at(Signals::default(), None, now + 1000, 10)
            .unwrap();
        let r = v.verify(&hb, now + 1000);
        assert!(r.problems.contains(&Problem::MonotonicRegressed));

        let bad_hello = Hello {
            build_hash: Hex32([0; 32]),
            ..c.hello()
        };
        assert_eq!(
            SessionVerifier::with_session_id(
                &bad_hello,
                VerifierConfig {
                    allowed_builds: vec![BUILD],
                    ..VerifierConfig::default()
                },
                "x".into(),
                T0
            )
            .unwrap_err(),
            Problem::BuildNotAllowed
        );
        let old_proto = Hello {
            protocol: 99,
            ..c.hello()
        };
        assert!(SessionVerifier::new(&old_proto, VerifierConfig::default(), T0).is_err());
    }

    #[test]
    fn speed_hack_detected() {
        let mut c = client(0);
        let mut v = verifier(&c.hello(), 0);
        // Client monotonic clock runs twice as fast as the server clock.
        for step in 0..=8u64 {
            let server = T0 + step * 5000;
            let ch = v.issue_challenge_with_nonce(server, nonce(step + 100));
            c.handle_challenge(&ch);
            let hb = c
                .heartbeat_at(Signals::default(), None, T0 + step * 10_000, step * 10_000)
                .unwrap();
            let r = v.verify(&hb, server);
            if step * 5000 >= 30_000 {
                assert!(
                    r.problems.contains(&Problem::SpeedMismatch {
                        ratio_ppm: 2_000_000
                    }),
                    "step {step}: {:?}",
                    r.problems
                );
            } else {
                assert!(r.ok, "step {step}: {:?}", r.problems);
            }
        }
    }

    #[test]
    fn json_shapes() {
        let mut c = client(0);
        let mut v = verifier(&c.hello(), 0);
        let hello_json = serde_json::to_value(c.hello()).unwrap();
        assert_eq!(hello_json["protocol"], 1);
        assert_eq!(hello_json["build_hash"], BUILD.to_hex());
        let hb = round(&mut c, &mut v, 1);
        let text = serde_json::to_string(&hb).unwrap();
        let back: Heartbeat = serde_json::from_str(&text).unwrap();
        assert_eq!(back, hb);
        assert!(v.verify(&back, T0 + 1000).ok);
        let p = serde_json::to_value(Problem::ReplayedCounter { last: 1, got: 1 }).unwrap();
        assert_eq!(p["kind"], "replayed_counter");
        assert!(!Problem::BadSignature.to_string().is_empty());
    }

    #[test]
    fn signing_bytes_layout() {
        let mut c = client(0);
        let mut v = verifier(&c.hello(), 0);
        let hb = round(&mut c, &mut v, 1);
        let b = hb.signing_bytes();
        assert_eq!(&b[0..4], &19u32.to_be_bytes());
        assert_eq!(&b[4..23], b"valkyr-heartbeat-v1");
        assert_eq!(&b[23..27], &2u32.to_be_bytes());
        assert_eq!(&b[27..29], b"s1");
        assert_eq!(&b[29..33], &8u32.to_be_bytes());
        assert_eq!(&b[33..41], &1u64.to_be_bytes());
        // Absent next_key: trailing empty frame.
        assert_eq!(&b[b.len() - 4..], &0u32.to_be_bytes());
    }
}
