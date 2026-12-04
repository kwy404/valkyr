//! Real time user mode detection for valkyr (protection tier 2, made
//! stronger by the optional kernel sensor of tier 3).
//!
//! The crate is split in two halves:
//!
//! * Pure logic, unit tested on every platform: PE parsing ([`pe`]),
//!   wildcard byte patterns ([`pattern`]), hook and import patch
//!   classification ([`hooks`], [`imports`]), memory and thread
//!   classification ([`memory`], [`threads`]), handle holders
//!   ([`handles`]), debug registers and exception counters ([`debugreg`]),
//!   synthetic input ([`input`]), signed signature packs ([`pack`]), typed
//!   findings ([`finding`]), the signed finding stream ([`stream`]) and its
//!   server side verifier ([`verify`]), and the scheduler that ties them
//!   together ([`scanner`]).
//! * Platform probes in [`sys`], the only module with `unsafe` code. They
//!   look at the game's own process, plus the minimum system metadata a
//!   check needs (process and driver names compared locally against the
//!   signature pack, and the system handle table filtered to handles that
//!   point at the game). They never read another process's memory or
//!   files.
//!
//! Nothing in this crate decides a punishment. Every finding is a typed
//! signal with evidence, signed and streamed to the game server, where
//! [`verify::StreamVerifier`] turns it into `valkyr_core` flags with capped
//! severities that the trust model combines with everything else.

#![deny(unsafe_code)]
#![deny(missing_docs)]

pub mod debugreg;
pub mod finding;
pub mod handles;
pub mod hooks;
pub mod imports;
pub mod input;
pub mod memory;
pub mod model;
pub mod pack;
pub mod pattern;
pub mod pe;
pub mod scanner;
pub mod stream;
pub mod threads;
pub mod verify;

#[allow(unsafe_code)]
pub mod sys;

mod hex;

pub use finding::{Finding, Signal};
pub use pack::{Pack, PackError};
pub use scanner::{Probes, ScanPolicy, Scanner};
pub use stream::FindingStream;
pub use verify::StreamVerifier;
