//! User mode client helpers for valkyr: signed heartbeats, integrity
//! manifests, protected values and tamper signals.
//!
//! valkyr is server authoritative: the server decides, the client only
//! reports. This crate gives a game the client half of that conversation:
//!
//! * [`protocol`]: wire types ([`protocol::Hello`], [`protocol::Challenge`],
//!   [`protocol::Heartbeat`]) and the server side
//!   [`protocol::SessionVerifier`].
//! * [`session`]: [`session::ClientSession`], which owns the ed25519 session
//!   key, answers challenges with signed heartbeats and rotates keys.
//! * [`integrity`]: file manifests for the files the game lists, and a
//!   watch on the in memory code section.
//! * [`protected`]: [`protected::Protected`] values and
//!   [`protected::Canary`] decoys against memory editing.
//! * [`signals`]: individual tamper signals, their collector and a jittered
//!   scheduler.
//! * [`clock`]: monotonic against wall and server clock comparison.
//!
//! The crate contains no `unsafe` code; the few OS calls live in the
//! audited `valkyr-sys` crate. It never injects code, never opens or reads
//! other processes, never installs drivers and never scans user files
//! beyond the files the game lists in its manifest.
//!
//! # Privacy
//!
//! Every signal is computed locally. This table states exactly what leaves
//! the machine inside a heartbeat. Signals marked opt in are off unless the
//! game enables them in [`signals::SignalConfig`].
//!
//! | Field | Default | What is sent |
//! |---|---|---|
//! | `client_key`, `next_key` | always | random ed25519 public keys, fresh per session, not tied to the machine or the user |
//! | `build_hash` | always | SHA-256 of the game build, chosen by the game |
//! | `manifest_root` | always | one SHA-256 over the game's own listed files (paths, sizes, hashes stay local) |
//! | `code_hash` | when the game passes it | SHA-256 of the game's own in memory code section |
//! | `client_time_ms`, `monotonic_ms` | always | wall clock and time since session start |
//! | `signals.debugger` | on | one state: a debugger is attached to the game process |
//! | `signals.hardware_breakpoints` | on | one state: debug registers set on the collecting thread |
//! | `signals.timing_anomaly` | on | one state from timing a fixed workload |
//! | `signals.hypervisor` | on | one state from CPUID, a hint only, never treated as cheating |
//! | `signals.preload_env` | on | one state: `LD_PRELOAD` / `DYLD_INSERT_LIBRARIES` is set for the game; the value is not sent |
//! | `signals.unexpected_modules` | **opt in** | a count and the SHA-256 of each unexpected module *file name*; never paths, never the allowed modules |
//! | `signals.overlay_windows` | **opt in** | for each window covering the game: SHA-256 of a per session random salt plus the title (the title itself is never sent and cannot be correlated across sessions), and four flags (topmost, layered, click through, same process) |
//! | `signals.clock` | on | one state, a count of wall clock jumps, the largest jump, and the client to server speed ratio |
//! | `signals.code_drift` | on | one state: the game's code section changed since startup |
//!
//! Nothing else is collected: no hardware identifiers, no user names, no
//! process lists, no file lists outside the manifest, no screenshots.
//!
//! # Example
//!
//! See `examples/heartbeat.rs` for a full handshake in one process.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod clock;
pub mod hex;
pub mod integrity;
pub mod protected;
pub mod protocol;
mod rng;
pub mod session;
pub mod signals;

pub use hex::{Hex32, Hex64};
pub use integrity::{CodeWatch, Manifest, Mismatch};
pub use protected::{Canary, Protected, Shield, Tampered};
pub use protocol::{
    Challenge, Heartbeat, HeartbeatReport, Hello, Problem, SessionVerifier, VerifierConfig,
};
pub use session::{ClientConfig, ClientSession, SessionError};
pub use signals::{Check, Scheduler, SignalCollector, SignalConfig, Signals};
