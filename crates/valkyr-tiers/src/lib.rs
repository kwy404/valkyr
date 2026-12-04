//! Protection tiers for valkyr.
//!
//! valkyr protects a game in up to three layers. The game server operator
//! chooses, per game, which layers are expected; the player chooses
//! whether the kernel layer may run on their machine.
//!
//! | Tier | Where it runs | Default | What it is |
//! |---|---|---|---|
//! | 1 | game server | always on | `valkyr-core` detection on telemetry, trust ledger, review jury (`valkyr-server`) |
//! | 2 | game process, user mode | on when the game ships `valkyr-client` | signed heartbeats, integrity manifest, protected values, tamper signals |
//! | 3 | operating system kernel | **off**, player opt in | handle access filtering and driver load reports (Windows), eBPF LSM (Linux), Endpoint Security (macOS) |
//!
//! Tier 1 is never optional and is the only tier that decides anything:
//! tiers 2 and 3 produce hints that feed the same explainable flags and
//! trust ledger. A missing tier never bans anybody; it can only make a
//! server refuse to start a match when the operator requires that tier.
//!
//! Modules:
//!
//! * [`policy`]: the operator's per game policy file.
//! * [`consent`]: the player's tier 3 consent record.
//! * [`admission`]: the client side decision (may this game start, which
//!   tier runs).
//! * [`statement`]: what the client tells the server about its tiers, and
//!   the kernel summary built from verified sensor batches.
//! * [`gate`]: the server side check of a statement against the policy,
//!   producing `valkyr_core` flags.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod admission;
pub mod consent;
pub mod gate;
pub mod policy;
pub mod statement;

pub use admission::{admit, Admission, SensorAvailability};
pub use consent::Consent;
pub use gate::{GateDecision, TierGate};
pub use policy::{GamePolicy, KernelMode, PolicyFile, Tier};
pub use statement::{KernelSummary, SensorState, TierStatement};
