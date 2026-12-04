//! Server side verification of the finding stream.
//!
//! [`StreamVerifier`] checks every batch (signature, session, sequence,
//! hash chain, nonce freshness, size) and turns accepted findings into
//! `valkyr_core` flags in the `client` category. Severities are capped
//! per signal ([`Signal::severity_cap`]) whatever the client claims, so
//! the client can add evidence to the trust model but never decide alone.
//!
//! It also watches the stream itself:
//!
//! * `client.scan.silent`: no batch for longer than the silence limit
//!   (scanner killed, or the stream blocked);
//! * `client.scan.frozen`: the client's monotonic clock advances much
//!   slower than the server's (the process was suspended and resumed);
//! * `client.scan.stalled`: batches keep arriving but the pass counter
//!   does not move (the scanning thread was stopped and something else
//!   keeps signing empty batches);
//! * `client.scan.stream_invalid` and `client.scan.stream_gap`: protocol
//!   violations and lost batches.

use crate::finding::{Finding, Signal};
use crate::hex;
use crate::stream::{BatchBody, Envelope, StreamHello, BATCH_CONTEXT, MAX_FINDINGS};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use sha2::{Digest, Sha256};
use std::collections::{HashSet, VecDeque};
use valkyr_core::flag::{Category, Evidence, Flag};
use valkyr_core::PlayerId;

/// Tunables. The defaults match a scanner pass every 5 seconds.
#[derive(Clone, Debug)]
pub struct VerifyConfig {
    /// Expected time between batches.
    pub interval_ms: u64,
    /// Silence longer than this raises `client.scan.silent`.
    pub silence_ms: u64,
    /// Batches without pass progress before `client.scan.stalled`.
    pub stall_batches: u32,
    /// How many recent nonces a batch may echo.
    pub nonce_window: usize,
    /// Largest body accepted.
    pub max_body: usize,
    /// Client to server clock rate under which the client counts as
    /// frozen, measured over at least `3 * interval_ms`.
    pub min_rate: f64,
}

impl Default for VerifyConfig {
    fn default() -> Self {
        VerifyConfig {
            interval_ms: 5_000,
            silence_ms: 20_000,
            stall_batches: 4,
            nonce_window: 4,
            max_body: 128 * 1024,
            min_rate: 0.5,
        }
    }
}

/// A protocol problem with one batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StreamProblem {
    /// Not a valid envelope or body.
    Malformed,
    /// Larger than the configured limit.
    Oversize,
    /// The signature does not verify with the stream key.
    BadSignature,
    /// The body names another session.
    WrongSession,
    /// The sequence number was already seen.
    Replay(u64),
    /// Batches were skipped.
    Gap {
        /// Expected sequence number.
        expected: u64,
        /// Received sequence number.
        got: u64,
    },
    /// The previous hash does not match the last accepted body.
    BrokenChain,
    /// The nonce is not one the server issued recently.
    UnknownNonce,
    /// The client sent more findings than allowed.
    TooManyFindings,
}

/// Result of one [`StreamVerifier::ingest`] call.
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    /// Whether the batch was accepted.
    pub accepted: bool,
    /// Flags for the trust model (findings and stream problems).
    pub flags: Vec<Flag>,
    /// Problems found.
    pub problems: Vec<StreamProblem>,
    /// The accepted findings, as sent.
    pub findings: Vec<Finding>,
}

/// Why a hello was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HelloError {
    /// Key or signature is not valid hex or not a valid key.
    Malformed,
    /// Signature does not verify.
    BadSignature,
    /// Session id does not match the heartbeat session.
    WrongSession,
}

/// Verifies one session's stream.
pub struct StreamVerifier {
    key: VerifyingKey,
    session_id: String,
    cfg: VerifyConfig,
    next_seq: u64,
    prev: Option<[u8; 32]>,
    nonces: VecDeque<[u8; 32]>,
    start: Option<(u64, u64)>,
    last_rx_ms: u64,
    last_passes: u64,
    no_progress: u32,
    silent_reported: bool,
    frozen_reported: bool,
    stalled_reported: bool,
    pack_version: u64,
    reported: HashSet<(Signal, Option<String>)>,
}

fn sig_summary(s: Signal) -> &'static str {
    match s {
        Signal::CodeModified => "Game code changed while running",
        Signal::ReadOnlyDataModified => "Game read only data changed while running",
        Signal::ScannerTampered => "The anti-cheat scanner's own code changed",
        Signal::InlineHook => "A watched function was redirected",
        Signal::ImportPatched => "An import table entry was redirected",
        Signal::ExportPatched => "An export table entry was redirected",
        Signal::HardwareBreakpoint => "Hardware breakpoints armed on game threads",
        Signal::UnexpectedException => "Unexpected single step or guard page exceptions",
        Signal::UnsignedModule => "Unsigned module not allowed by the studio",
        Signal::SuspiciousModulePath => "Module loaded from a temporary or download folder",
        Signal::ManualMappedImage => "A manually mapped image in executable memory",
        Signal::UnbackedExecutable => "Executable memory without a backing image",
        Signal::PatternMatch => "A known cheat byte pattern in game memory",
        Signal::ForeignThread => "A thread started outside every module",
        Signal::LoadLibraryThread => "A thread started at a library loader (remote injection)",
        Signal::MemoryHandleHolder => "Another process holds memory rights to the game",
        Signal::KnownTool => "A known cheat tool is running",
        Signal::KnownToolWindow => "A known cheat tool window is open",
        Signal::KnownDriver => "A known cheat or abused driver is loaded",
        Signal::DebuggerAttached => "A debugger is attached to the game",
        Signal::Overlay => "A click through overlay from another process covers the game",
        Signal::SyntheticInput => "High share of injected input",
        Signal::VirtualMachine => "Virtual machine hint (informational)",
        Signal::Preload => "A library preload mechanism is in use",
        Signal::Tracer => "The game is being traced",
        Signal::ProcMemWriter => "Another process opened the game's memory file for writing",
        Signal::BpfProgram => "BPF programs were loaded during the session",
        Signal::CodeSignatureInvalid => "The game's code signature is no longer valid",
        Signal::PackStale => "The signature pack is missing or expired",
    }
}

fn stream_flag(
    rule: &str,
    player: PlayerId,
    now_ms: u64,
    severity: f64,
    summary: String,
    evidence: Vec<Evidence>,
) -> Flag {
    Flag::new(
        rule,
        Category::Client,
        player,
        now_ms,
        severity,
        summary,
        evidence,
    )
}

impl StreamVerifier {
    /// Opens a verifier from the client's hello. `session_id` is the one
    /// the heartbeat verifier assigned.
    pub fn open(
        hello: &StreamHello,
        session_id: &str,
        cfg: VerifyConfig,
        now_ms: u64,
    ) -> Result<Self, HelloError> {
        if hello.session_id != session_id {
            return Err(HelloError::WrongSession);
        }
        let key = hex::decode::<32>(&hello.stream_key).ok_or(HelloError::Malformed)?;
        let key = VerifyingKey::from_bytes(&key).map_err(|_| HelloError::Malformed)?;
        let sig = hex::decode::<64>(&hello.sig).ok_or(HelloError::Malformed)?;
        key.verify(&hello.signing_bytes(), &Signature::from_bytes(&sig))
            .map_err(|_| HelloError::BadSignature)?;
        Ok(StreamVerifier {
            key,
            session_id: session_id.into(),
            cfg,
            next_seq: 0,
            prev: Some([0; 32]),
            nonces: VecDeque::new(),
            start: None,
            last_rx_ms: now_ms,
            last_passes: 0,
            no_progress: 0,
            silent_reported: false,
            frozen_reported: false,
            stalled_reported: false,
            pack_version: hello.pack_version,
            reported: HashSet::new(),
        })
    }

    /// Records a nonce the server sent to the client (the heartbeat
    /// challenge nonce). Batches must echo one of the recent ones.
    pub fn remember_nonce(&mut self, nonce: [u8; 32]) {
        self.nonces.push_back(nonce);
        while self.nonces.len() > self.cfg.nonce_window.max(1) {
            self.nonces.pop_front();
        }
    }

    /// Pack version the client reported last.
    pub fn pack_version(&self) -> u64 {
        self.pack_version
    }

    fn problem_flag(&self, p: &StreamProblem, player: PlayerId, now_ms: u64) -> Flag {
        match p {
            StreamProblem::Gap { expected, got } => stream_flag(
                "client.scan.stream_gap",
                player,
                now_ms,
                0.15,
                "Scanner batches are missing".into(),
                vec![Evidence::info(
                    "missing_batches",
                    got.saturating_sub(*expected) as f64,
                    "count",
                )],
            ),
            other => stream_flag(
                "client.scan.stream_invalid",
                player,
                now_ms,
                0.3,
                format!("Scanner batch rejected: {other:?}"),
                Vec::new(),
            ),
        }
    }

    /// Verifies one batch and returns the flags it produces.
    pub fn ingest(&mut self, env: &Envelope, player: PlayerId, now_ms: u64) -> Outcome {
        let mut out = Outcome::default();
        let reject = |out: &mut Outcome, me: &Self, p: StreamProblem| {
            out.flags.push(me.problem_flag(&p, player, now_ms));
            out.problems.push(p);
        };
        if env.body.len() > self.cfg.max_body {
            reject(&mut out, self, StreamProblem::Oversize);
            return out;
        }
        let Some(sig) = hex::decode::<64>(&env.sig) else {
            reject(&mut out, self, StreamProblem::Malformed);
            return out;
        };
        let mut msg = BATCH_CONTEXT.to_vec();
        msg.extend_from_slice(env.body.as_bytes());
        if self.key.verify(&msg, &Signature::from_bytes(&sig)).is_err() {
            reject(&mut out, self, StreamProblem::BadSignature);
            return out;
        }
        let Ok(body) = serde_json::from_str::<BatchBody>(&env.body) else {
            reject(&mut out, self, StreamProblem::Malformed);
            return out;
        };
        if body.session_id != self.session_id {
            reject(&mut out, self, StreamProblem::WrongSession);
            return out;
        }
        if body.seq < self.next_seq {
            reject(&mut out, self, StreamProblem::Replay(body.seq));
            return out;
        }
        let Some(nonce) = hex::decode::<32>(&body.nonce) else {
            reject(&mut out, self, StreamProblem::Malformed);
            return out;
        };
        // Before the first challenge the client echoes zeros.
        if !(self.nonces.contains(&nonce) || (self.nonces.is_empty() && nonce == [0; 32])) {
            reject(&mut out, self, StreamProblem::UnknownNonce);
            return out;
        }
        if body.findings.len() > MAX_FINDINGS {
            reject(&mut out, self, StreamProblem::TooManyFindings);
            return out;
        }
        if body.seq > self.next_seq {
            let p = StreamProblem::Gap {
                expected: self.next_seq,
                got: body.seq,
            };
            out.flags.push(self.problem_flag(&p, player, now_ms));
            out.problems.push(p);
        } else if let Some(prev) = self.prev {
            if hex::decode::<32>(&body.prev) != Some(prev) {
                reject(&mut out, self, StreamProblem::BrokenChain);
                return out;
            }
        }
        // Accepted.
        out.accepted = true;
        self.next_seq = body.seq + 1;
        self.prev = Some(Sha256::digest(env.body.as_bytes()).into());
        self.last_rx_ms = now_ms;
        self.silent_reported = false;
        self.pack_version = body.pack_version;
        self.liveness(&body, player, now_ms, &mut out.flags);
        for f in &body.findings {
            if !self.reported.insert(f.dedupe_key()) {
                continue;
            }
            let cap = f.signal.severity_cap();
            let severity = if f.weight.is_finite() {
                f.weight.clamp(0.0, cap)
            } else {
                cap
            };
            let summary = match &f.subject {
                Some(s) => format!("{} ({s})", sig_summary(f.signal)),
                None => sig_summary(f.signal).to_string(),
            };
            let evidence = f
                .evidence
                .iter()
                .map(|e| Evidence::info(&e.name, e.value, &e.unit))
                .collect();
            out.flags.push(stream_flag(
                f.signal.rule(),
                player,
                now_ms,
                severity,
                summary,
                evidence,
            ));
        }
        if body.dropped > 0 {
            out.flags.push(stream_flag(
                "client.scan.findings_dropped",
                player,
                now_ms,
                0.05,
                "The client had more findings than fit in one batch".into(),
                vec![Evidence::info("dropped", body.dropped as f64, "count")],
            ));
        }
        out.findings = body.findings;
        out
    }

    fn liveness(&mut self, body: &BatchBody, player: PlayerId, now_ms: u64, flags: &mut Vec<Flag>) {
        let (s0, c0) = *self.start.get_or_insert((now_ms, body.client_ms));
        let server_elapsed = now_ms.saturating_sub(s0);
        let client_elapsed = body.client_ms.saturating_sub(c0);
        if server_elapsed >= 3 * self.cfg.interval_ms && !self.frozen_reported {
            let rate = client_elapsed as f64 / server_elapsed as f64;
            if rate < self.cfg.min_rate {
                self.frozen_reported = true;
                flags.push(stream_flag(
                    "client.scan.frozen",
                    player,
                    now_ms,
                    0.3,
                    "The client clock stood still while the server's ran (process suspended)"
                        .into(),
                    vec![Evidence::new(
                        "client_clock_rate",
                        rate,
                        self.cfg.min_rate,
                        "ratio",
                    )],
                ));
            }
        }
        if body.seq > 0 && body.passes <= self.last_passes {
            self.no_progress += 1;
        } else {
            self.no_progress = 0;
            self.stalled_reported = false;
        }
        self.last_passes = self.last_passes.max(body.passes);
        if self.no_progress >= self.cfg.stall_batches && !self.stalled_reported {
            self.stalled_reported = true;
            flags.push(stream_flag(
                "client.scan.stalled",
                player,
                now_ms,
                0.3,
                "Scanner batches arrive but no scan pass completes".into(),
                vec![Evidence::new(
                    "batches_without_progress",
                    self.no_progress as f64,
                    self.cfg.stall_batches as f64,
                    "count",
                )],
            ));
        }
    }

    /// Call periodically (for example on every heartbeat). Raises
    /// `client.scan.silent` once per silent period.
    pub fn tick(&mut self, player: PlayerId, now_ms: u64) -> Vec<Flag> {
        let quiet = now_ms.saturating_sub(self.last_rx_ms);
        if quiet > self.cfg.silence_ms && !self.silent_reported {
            self.silent_reported = true;
            return vec![stream_flag(
                "client.scan.silent",
                player,
                now_ms,
                0.35,
                "The scanner stopped sending batches".into(),
                vec![Evidence::new(
                    "silence",
                    quiet as f64,
                    self.cfg.silence_ms as f64,
                    "ms",
                )],
            )];
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::FindingStream;

    fn setup() -> (FindingStream, StreamVerifier) {
        let mut s = FindingStream::from_seed([5; 32], "sess");
        let hello = s.hello(7, [1; 32]);
        let v = StreamVerifier::open(&hello, "sess", VerifyConfig::default(), 0).unwrap();
        (s, v)
    }

    #[test]
    fn hello_checks() {
        let mut s = FindingStream::from_seed([5; 32], "sess");
        let hello = s.hello(7, [1; 32]);
        assert_eq!(
            StreamVerifier::open(&hello, "other", VerifyConfig::default(), 0).err(),
            Some(HelloError::WrongSession)
        );
        let mut bad = hello.clone();
        bad.pack_version = 8;
        assert_eq!(
            StreamVerifier::open(&bad, "sess", VerifyConfig::default(), 0).err(),
            Some(HelloError::BadSignature)
        );
        let mut bad = hello;
        bad.stream_key = "xx".into();
        assert_eq!(
            StreamVerifier::open(&bad, "sess", VerifyConfig::default(), 0).err(),
            Some(HelloError::Malformed)
        );
    }

    #[test]
    fn accepts_and_caps_findings_once() {
        let (mut s, mut v) = setup();
        let vm = Finding::new(Signal::VirtualMachine).weight(1.0);
        let tool = Finding::new(Signal::KnownTool)
            .weight(0.9)
            .subject("tool.cheat_engine");
        let o = v.ingest(&s.seal_at(vec![vm, tool.clone()], 1, 0), 1, 0);
        assert!(o.accepted && o.problems.is_empty());
        assert_eq!(o.flags.len(), 2);
        assert_eq!(o.flags[0].severity, 0.02);
        assert_eq!(o.flags[1].severity, 0.6);
        assert!(o.flags[1].summary.contains("tool.cheat_engine"));
        assert!(o.flags.iter().all(|f| f.category == Category::Client));
        // Same finding again: no new flag.
        let o = v.ingest(&s.seal_at(vec![tool], 2, 5000), 1, 5000);
        assert!(o.accepted && o.flags.is_empty());
    }

    #[test]
    fn rejects_replay_tamper_and_foreign_nonce() {
        let (mut s, mut v) = setup();
        let a = s.seal_at(vec![], 1, 0);
        assert!(v.ingest(&a, 1, 0).accepted);
        let o = v.ingest(&a, 1, 10);
        assert_eq!(o.problems, [StreamProblem::Replay(0)]);
        let mut t = s.seal_at(vec![], 2, 10);
        t.body = t.body.replace("\"passes\":2", "\"passes\":3");
        assert_eq!(v.ingest(&t, 1, 10).problems, [StreamProblem::BadSignature]);
        // The tampered batch consumed seq 1 on the client: the next one is a gap.
        v.remember_nonce([9; 32]);
        s.on_challenge(&"08".repeat(32));
        let o = v.ingest(&s.seal_at(vec![], 3, 20), 1, 20);
        assert_eq!(o.problems, [StreamProblem::UnknownNonce]);
        s.on_challenge(&"09".repeat(32));
        let o = v.ingest(&s.seal_at(vec![], 4, 30), 1, 30);
        assert!(o.accepted);
        assert_eq!(
            o.problems,
            [StreamProblem::Gap {
                expected: 1,
                got: 3
            }]
        );
        assert_eq!(o.flags[0].rule, "client.scan.stream_gap");
    }

    #[test]
    fn broken_chain_is_rejected() {
        let (mut s, mut v) = setup();
        let mut other = FindingStream::from_seed([5; 32], "sess");
        assert!(
            v.ingest(&s.seal_at(vec![Finding::new(Signal::Overlay)], 1, 0), 1, 0)
                .accepted
        );
        // Same key, same seq 1, but chained onto a different body.
        other.seal_at(vec![], 1, 0);
        let forged = other.seal_at(vec![], 2, 10);
        assert_eq!(
            v.ingest(&forged, 1, 10).problems,
            [StreamProblem::BrokenChain]
        );
    }

    #[test]
    fn silence_freeze_and_stall() {
        let (mut s, mut v) = setup();
        assert!(v.tick(1, 10_000).is_empty());
        let f = v.tick(1, 25_000);
        assert_eq!(f[0].rule, "client.scan.silent");
        assert!(v.tick(1, 30_000).is_empty(), "reported once");
        // Client clock barely moves over 30 s of server time.
        assert!(v.ingest(&s.seal_at(vec![], 1, 0), 1, 30_000).accepted);
        let o = v.ingest(&s.seal_at(vec![], 2, 1_000), 1, 60_000);
        assert!(o.flags.iter().any(|f| f.rule == "client.scan.frozen"));
        // Passes stop moving.
        let mut stalled = false;
        for i in 0..5u64 {
            let o = v.ingest(
                &s.seal_at(vec![], 2, 2_000 + i * 5_000),
                1,
                65_000 + i * 5_000,
            );
            stalled |= o.flags.iter().any(|f| f.rule == "client.scan.stalled");
        }
        assert!(stalled);
    }
}
