//! Wire types shared by the client and the server, and the server side
//! [`SessionVerifier`].
//!
//! # Message flow
//!
//! 1. Client sends [`Hello`] (its ed25519 public key, build hash, manifest
//!    root, protocol version).
//! 2. Server creates a [`SessionVerifier`] and answers with a [`Challenge`]
//!    carrying a fresh single use nonce.
//! 3. Client answers each challenge with exactly one signed [`Heartbeat`].
//! 4. Server checks it with [`SessionVerifier::verify`], gets a
//!    [`HeartbeatReport`], and issues the next challenge.
//!
//! # Canonical signing bytes
//!
//! A heartbeat signature covers the SHA-256 digest of a fixed binary
//! encoding. Every field is written as a *frame*: a 4 byte big endian
//! length followed by that many bytes. Integers are 8 byte big endian
//! (frame length 8), digests and keys are 32 raw bytes (frame length 32),
//! and an absent optional value is an empty frame (length 0). Fields, in
//! order:
//!
//! | # | Field | Content |
//! |---|---|---|
//! | 1 | domain | ASCII `valkyr-heartbeat-v1` |
//! | 2 | `session_id` | UTF-8 bytes |
//! | 3 | `counter` | u64 |
//! | 4 | `nonce` | 32 bytes |
//! | 5 | `client_time_ms` | u64 |
//! | 6 | `monotonic_ms` | u64 |
//! | 7 | `build_hash` | 32 bytes |
//! | 8 | `manifest_root` | 32 bytes |
//! | 9 | `code_hash` | 32 bytes or empty |
//! | 10 | `signals` | nested frames, see [`Signals::encode`] |
//! | 11 | `next_key` | 32 bytes or empty |
//!
//! `signature = Ed25519Sign(current_key, SHA-256(frames 1..=11))`. When
//! `next_key` is present the heartbeat is still signed by the current key,
//! which authorizes the switch; later heartbeats must be signed by the new
//! key.

use crate::hex::{Hex32, Hex64};
use crate::signals::{Check, Signals};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::fmt;

/// Protocol version spoken by this crate.
pub const PROTOCOL_VERSION: u16 = 1;

/// Domain separation string of the heartbeat signature.
pub const HEARTBEAT_DOMAIN: &str = "valkyr-heartbeat-v1";

/// Length prefixed binary writer used for canonical encodings.
#[derive(Debug, Default, Clone)]
pub struct Encoder {
    buf: Vec<u8>,
}

impl Encoder {
    /// Creates an empty encoder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes one frame: 4 byte big endian length, then the bytes.
    pub fn bytes(&mut self, b: &[u8]) {
        let len = u32::try_from(b.len()).expect("frame larger than 4 GiB");
        self.buf.extend_from_slice(&len.to_be_bytes());
        self.buf.extend_from_slice(b);
    }

    /// Writes a u64 as an 8 byte big endian frame.
    pub fn u64(&mut self, v: u64) {
        self.bytes(&v.to_be_bytes());
    }

    /// Writes a single byte frame.
    pub fn u8(&mut self, v: u8) {
        self.bytes(&[v]);
    }

    /// Writes a 32 byte value, or an empty frame for `None`.
    pub fn opt32(&mut self, v: Option<&Hex32>) {
        match v {
            Some(h) => self.bytes(&h.0),
            None => self.bytes(&[]),
        }
    }

    /// Returns the encoded bytes.
    pub fn finish(self) -> Vec<u8> {
        self.buf
    }
}

/// First message from the client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// Ed25519 public key of the session (hex).
    pub client_key: Hex32,
    /// SHA-256 of the game build (hex), compared to the server allow list.
    pub build_hash: Hex32,
    /// Root hash of the integrity manifest (hex), see
    /// [`crate::integrity::Manifest::root_hash`].
    pub manifest_root: Hex32,
    /// Protocol version, [`PROTOCOL_VERSION`].
    pub protocol: u16,
}

/// Server message carrying a fresh nonce the next heartbeat must echo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Challenge {
    /// Session identifier chosen by the server.
    pub session_id: String,
    /// Single use random nonce (hex, 32 bytes).
    pub nonce: Hex32,
    /// Server wall clock in milliseconds since the Unix epoch.
    pub server_time_ms: u64,
    /// The client must rotate its key at least every `rotate_after`
    /// heartbeats (0: no requirement).
    pub rotate_after: u64,
}

/// Signed periodic report from the client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heartbeat {
    /// Session identifier from the challenge.
    pub session_id: String,
    /// Strictly increasing counter, starts at 1.
    pub counter: u64,
    /// Echo of the latest server nonce.
    pub nonce: Hex32,
    /// Client wall clock, milliseconds since the Unix epoch.
    pub client_time_ms: u64,
    /// Client monotonic clock, milliseconds since the session started.
    pub monotonic_ms: u64,
    /// SHA-256 of the game build.
    pub build_hash: Hex32,
    /// Root hash of the integrity manifest.
    pub manifest_root: Hex32,
    /// SHA-256 of the in memory code section, if available.
    pub code_hash: Option<Hex32>,
    /// Tamper signals.
    pub signals: Signals,
    /// New public key when rotating (signed by the current key).
    pub next_key: Option<Hex32>,
    /// Ed25519 signature over the canonical signing digest.
    pub signature: Hex64,
}

impl Heartbeat {
    /// Canonical signing bytes (the preimage of the signed digest). See the
    /// module documentation for the layout.
    pub fn signing_bytes(&self) -> Vec<u8> {
        let mut e = Encoder::new();
        e.bytes(HEARTBEAT_DOMAIN.as_bytes());
        e.bytes(self.session_id.as_bytes());
        e.u64(self.counter);
        e.bytes(&self.nonce.0);
        e.u64(self.client_time_ms);
        e.u64(self.monotonic_ms);
        e.bytes(&self.build_hash.0);
        e.bytes(&self.manifest_root.0);
        e.opt32(self.code_hash.as_ref());
        e.bytes(&self.signals.encode());
        e.opt32(self.next_key.as_ref());
        e.finish()
    }

    /// SHA-256 of [`Heartbeat::signing_bytes`]; this is what gets signed.
    pub fn signing_digest(&self) -> [u8; 32] {
        Sha256::digest(self.signing_bytes()).into()
    }

    /// Checks the signature against a public key (strict ed25519
    /// verification).
    pub fn verify_signature(&self, key: &Hex32) -> bool {
        let Ok(vk) = VerifyingKey::from_bytes(&key.0) else {
            return false;
        };
        let sig = Signature::from_bytes(&self.signature.0);
        vk.verify_strict(&self.signing_digest(), &sig).is_ok()
    }
}

/// A problem found while checking a hello or a heartbeat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Problem {
    /// The client speaks another protocol version.
    UnsupportedProtocol {
        /// Version sent by the client.
        got: u16,
    },
    /// The client key is not a valid ed25519 public key.
    BadClientKey,
    /// The heartbeat names another session.
    WrongSession,
    /// The signature does not verify with the current session key.
    BadSignature,
    /// The counter did not increase (replayed or reordered heartbeat).
    ReplayedCounter {
        /// Last accepted counter.
        last: u64,
        /// Counter received.
        got: u64,
    },
    /// The nonce was never issued, or was already used.
    UnknownNonce,
    /// The nonce was issued too long ago.
    ExpiredNonce {
        /// Age of the nonce in milliseconds.
        age_ms: u64,
    },
    /// The build hash is not in the allow list.
    BuildNotAllowed,
    /// The build hash differs from the one sent in the hello.
    BuildChanged,
    /// The manifest root differs from the expected one (or from the hello).
    ManifestMismatch,
    /// Too much time passed since the previous heartbeat.
    Late {
        /// Observed gap in milliseconds.
        gap_ms: u64,
        /// Allowed gap in milliseconds.
        max_ms: u64,
    },
    /// Client wall clock moved differently from its monotonic clock.
    ClockJump {
        /// Wall clock progress minus monotonic progress, milliseconds.
        drift_ms: i64,
    },
    /// Client monotonic clock went backwards.
    MonotonicRegressed,
    /// Client monotonic clock runs at a different speed than the server
    /// clock (speed hack).
    SpeedMismatch {
        /// Client progress per server progress, parts per million.
        ratio_ppm: u64,
    },
    /// The key was used for more heartbeats than allowed without rotation.
    RotationOverdue {
        /// Heartbeats signed with the current key.
        used: u64,
        /// Allowed number.
        limit: u64,
    },
    /// The announced next key is not a valid ed25519 public key.
    BadNextKey,
}

impl Problem {
    /// Human readable explanation.
    pub fn explain(&self) -> String {
        match self {
            Problem::UnsupportedProtocol { got } => {
                format!("client protocol {got} is not supported (expected {PROTOCOL_VERSION})")
            }
            Problem::BadClientKey => "client key is not a valid ed25519 public key".into(),
            Problem::WrongSession => "heartbeat belongs to another session".into(),
            Problem::BadSignature => "signature does not verify with the session key".into(),
            Problem::ReplayedCounter { last, got } => {
                format!("counter {got} is not greater than the last accepted counter {last}")
            }
            Problem::UnknownNonce => "nonce was never issued or was already used".into(),
            Problem::ExpiredNonce { age_ms } => format!("nonce is {age_ms} ms old"),
            Problem::BuildNotAllowed => "build hash is not in the allow list".into(),
            Problem::BuildChanged => "build hash changed during the session".into(),
            Problem::ManifestMismatch => "manifest root does not match".into(),
            Problem::Late { gap_ms, max_ms } => {
                format!("{gap_ms} ms since the previous heartbeat (max {max_ms} ms)")
            }
            Problem::ClockJump { drift_ms } => {
                format!("wall clock drifted {drift_ms} ms from the monotonic clock")
            }
            Problem::MonotonicRegressed => "monotonic clock went backwards".into(),
            Problem::SpeedMismatch { ratio_ppm } => format!(
                "client clock runs at {}.{:06} times server speed",
                ratio_ppm / 1_000_000,
                ratio_ppm % 1_000_000
            ),
            Problem::RotationOverdue { used, limit } => {
                format!("key used for {used} heartbeats, rotation required every {limit}")
            }
            Problem::BadNextKey => "announced next key is not a valid public key".into(),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.explain())
    }
}

/// Outcome of [`SessionVerifier::verify`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeartbeatReport {
    /// `true` when no protocol problem was found. Tamper signals do not
    /// affect this flag: see `raised_signals`.
    pub ok: bool,
    /// Protocol and integrity problems.
    pub problems: Vec<Problem>,
    /// Signals as reported by the client (only trustworthy when the
    /// signature verified, that is when `problems` has no `bad_signature`).
    pub signals: Signals,
    /// Names of signals in the `detected` state, hint only signals
    /// excluded (see [`Signals::raised`]).
    pub raised_signals: Vec<String>,
}

/// Server side policy for a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifierConfig {
    /// Allowed build hashes. Empty means any build is accepted (useful in
    /// development only).
    pub allowed_builds: Vec<Hex32>,
    /// Expected manifest root, if the server knows it.
    pub expected_manifest_root: Option<Hex32>,
    /// Maximum time between two heartbeats (and between session start and
    /// the first heartbeat).
    pub max_gap_ms: u64,
    /// Required key rotation period in heartbeats (0: none).
    pub rotate_after: u64,
    /// Allowed difference between client wall clock and monotonic clock
    /// progress between two heartbeats.
    pub clock_tolerance_ms: u64,
    /// Minimum server time span before the speed ratio is judged.
    pub speed_window_ms: u64,
    /// Allowed deviation of the speed ratio from 1.0, parts per million.
    pub speed_tolerance_ppm: u64,
    /// Maximum number of outstanding nonces (oldest are dropped).
    pub max_outstanding_nonces: usize,
    /// Maximum age of a nonce when it is used.
    pub nonce_ttl_ms: u64,
}

impl Default for VerifierConfig {
    fn default() -> Self {
        VerifierConfig {
            allowed_builds: Vec::new(),
            expected_manifest_root: None,
            max_gap_ms: 30_000,
            rotate_after: 0,
            clock_tolerance_ms: 2_000,
            speed_window_ms: 30_000,
            speed_tolerance_ppm: 100_000,
            max_outstanding_nonces: 4,
            nonce_ttl_ms: 60_000,
        }
    }
}

/// Server side state of one client session.
#[derive(Debug, Clone)]
pub struct SessionVerifier {
    config: VerifierConfig,
    session_id: String,
    hello: Hello,
    key: Hex32,
    key_uses: u64,
    last_counter: u64,
    outstanding: VecDeque<(Hex32, u64)>,
    last_seen_ms: u64,
    last_clocks: Option<(u64, u64)>,
    speed_anchor: Option<(u64, u64)>,
}

fn random_bytes<const N: usize>() -> Result<[u8; N], getrandom::Error> {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b)?;
    Ok(b)
}

impl SessionVerifier {
    /// Creates a session from a hello with a random session id.
    /// `now_ms` is the server clock.
    pub fn new(hello: &Hello, config: VerifierConfig, now_ms: u64) -> Result<Self, Problem> {
        let id = random_bytes::<16>()
            .map(|b| crate::hex::encode(&b))
            .unwrap_or_else(|_| format!("s{now_ms:x}{:x}", crate::rng::entropy_u64()));
        Self::with_session_id(hello, config, id, now_ms)
    }

    /// Creates a session from a hello with a caller chosen session id.
    pub fn with_session_id(
        hello: &Hello,
        config: VerifierConfig,
        session_id: String,
        now_ms: u64,
    ) -> Result<Self, Problem> {
        if hello.protocol != PROTOCOL_VERSION {
            return Err(Problem::UnsupportedProtocol {
                got: hello.protocol,
            });
        }
        if VerifyingKey::from_bytes(&hello.client_key.0).is_err() {
            return Err(Problem::BadClientKey);
        }
        if !config.allowed_builds.is_empty() && !config.allowed_builds.contains(&hello.build_hash) {
            return Err(Problem::BuildNotAllowed);
        }
        if let Some(expected) = &config.expected_manifest_root {
            if *expected != hello.manifest_root {
                return Err(Problem::ManifestMismatch);
            }
        }
        Ok(SessionVerifier {
            config,
            session_id,
            hello: hello.clone(),
            key: hello.client_key,
            key_uses: 0,
            last_counter: 0,
            outstanding: VecDeque::new(),
            last_seen_ms: now_ms,
            last_clocks: None,
            speed_anchor: None,
        })
    }

    /// Session identifier.
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Public key currently expected to sign heartbeats.
    pub fn current_key(&self) -> Hex32 {
        self.key
    }

    /// Last accepted counter (0 before the first heartbeat).
    pub fn last_counter(&self) -> u64 {
        self.last_counter
    }

    /// Issues a challenge with a nonce from the OS random generator.
    pub fn issue_challenge(&mut self, now_ms: u64) -> Result<Challenge, getrandom::Error> {
        let nonce = random_bytes::<32>()?;
        Ok(self.issue_challenge_with_nonce(now_ms, nonce))
    }

    /// Issues a challenge with server supplied entropy. The caller must
    /// never reuse a nonce.
    pub fn issue_challenge_with_nonce(&mut self, now_ms: u64, nonce: [u8; 32]) -> Challenge {
        let nonce = Hex32(nonce);
        self.outstanding.push_back((nonce, now_ms));
        while self.outstanding.len() > self.config.max_outstanding_nonces.max(1) {
            self.outstanding.pop_front();
        }
        Challenge {
            session_id: self.session_id.clone(),
            nonce,
            server_time_ms: now_ms,
            rotate_after: self.config.rotate_after,
        }
    }

    fn report(&self, problems: Vec<Problem>, hb: &Heartbeat) -> HeartbeatReport {
        HeartbeatReport {
            ok: problems.is_empty(),
            problems,
            signals: hb.signals.clone(),
            raised_signals: hb.signals.raised().into_iter().map(String::from).collect(),
        }
    }

    /// Verifies a heartbeat received at server time `now_ms` and updates
    /// the session state.
    ///
    /// Heartbeats with a wrong session, a bad signature or a replayed
    /// counter are rejected without changing any state. Otherwise the
    /// counter advances, the nonce is consumed and a valid `next_key` is
    /// adopted, even if other problems are reported.
    pub fn verify(&mut self, hb: &Heartbeat, now_ms: u64) -> HeartbeatReport {
        if hb.session_id != self.session_id {
            return self.report(vec![Problem::WrongSession], hb);
        }
        if !hb.verify_signature(&self.key) {
            return self.report(vec![Problem::BadSignature], hb);
        }
        if hb.counter <= self.last_counter {
            let p = Problem::ReplayedCounter {
                last: self.last_counter,
                got: hb.counter,
            };
            return self.report(vec![p], hb);
        }
        let mut problems = Vec::new();
        self.last_counter = hb.counter;

        match self.outstanding.iter().position(|(n, _)| *n == hb.nonce) {
            Some(i) => {
                let (_, issued) = self.outstanding.remove(i).expect("index in range");
                let age_ms = now_ms.saturating_sub(issued);
                if age_ms > self.config.nonce_ttl_ms {
                    problems.push(Problem::ExpiredNonce { age_ms });
                }
            }
            None => problems.push(Problem::UnknownNonce),
        }

        if !self.config.allowed_builds.is_empty()
            && !self.config.allowed_builds.contains(&hb.build_hash)
        {
            problems.push(Problem::BuildNotAllowed);
        }
        if hb.build_hash != self.hello.build_hash {
            problems.push(Problem::BuildChanged);
        }
        let expected_root = self
            .config
            .expected_manifest_root
            .unwrap_or(self.hello.manifest_root);
        if hb.manifest_root != expected_root {
            problems.push(Problem::ManifestMismatch);
        }

        let gap_ms = now_ms.saturating_sub(self.last_seen_ms);
        if gap_ms > self.config.max_gap_ms {
            problems.push(Problem::Late {
                gap_ms,
                max_ms: self.config.max_gap_ms,
            });
        }
        self.last_seen_ms = now_ms;

        self.check_clocks(hb, now_ms, &mut problems);

        self.key_uses += 1;
        if self.config.rotate_after > 0 && self.key_uses > self.config.rotate_after {
            problems.push(Problem::RotationOverdue {
                used: self.key_uses,
                limit: self.config.rotate_after,
            });
        }
        if let Some(next) = &hb.next_key {
            if VerifyingKey::from_bytes(&next.0).is_ok() {
                self.key = *next;
                self.key_uses = 0;
            } else {
                problems.push(Problem::BadNextKey);
            }
        }
        self.report(problems, hb)
    }

    fn check_clocks(&mut self, hb: &Heartbeat, now_ms: u64, problems: &mut Vec<Problem>) {
        if let Some((last_wall, last_mono)) = self.last_clocks {
            if hb.monotonic_ms < last_mono {
                problems.push(Problem::MonotonicRegressed);
            } else {
                let dw = i128::from(hb.client_time_ms) - i128::from(last_wall);
                let dm = i128::from(hb.monotonic_ms - last_mono);
                let drift = dw - dm;
                if drift.unsigned_abs() > u128::from(self.config.clock_tolerance_ms) {
                    let drift_ms =
                        i64::try_from(drift).unwrap_or(if drift < 0 { i64::MIN } else { i64::MAX });
                    problems.push(Problem::ClockJump { drift_ms });
                }
            }
        }
        self.last_clocks = Some((hb.client_time_ms, hb.monotonic_ms));

        match self.speed_anchor {
            None => self.speed_anchor = Some((now_ms, hb.monotonic_ms)),
            Some((server0, mono0)) => {
                let server_span = now_ms.saturating_sub(server0);
                if server_span >= self.config.speed_window_ms.max(1) && hb.monotonic_ms >= mono0 {
                    let client_span = u128::from(hb.monotonic_ms - mono0);
                    let ratio = client_span * 1_000_000 / u128::from(server_span);
                    let ratio_ppm = u64::try_from(ratio).unwrap_or(u64::MAX);
                    if ratio_ppm.abs_diff(1_000_000) > self.config.speed_tolerance_ppm {
                        problems.push(Problem::SpeedMismatch { ratio_ppm });
                    }
                }
            }
        }
    }
}

/// Converts a [`Check`] to its canonical byte code.
pub(crate) fn check_code(c: Check) -> u8 {
    match c {
        Check::NotChecked => 0,
        Check::Unsupported => 1,
        Check::Clear => 2,
        Check::Detected => 3,
    }
}
