//! # valkyr-core
//!
//! Server side cheat detection for multiplayer games. The game server feeds
//! telemetry [`Event`]s into an [`Engine`]; the engine runs movement, view,
//! combat, aim, information advantage, network and economy checks, and turns
//! the resulting [`Flag`]s into [`Verdict`]s through a Bayesian trust ledger
//! and a policy the game chooses.
//!
//! Principles:
//!
//! * The server is the authority. Nothing here trusts the client; client
//!   signals are hints that raise suspicion slightly and never decide.
//! * Every flag is explainable: it names the rule, the measured values and
//!   the limits they were compared to.
//! * No single event bans anybody. Enforcing actions need evidence from
//!   several rules, evidence decays, and permanent bans are off by default.
//! * Deterministic: the engine never reads a clock or a random source, so a
//!   [`Recording`] replays to the same verdicts anywhere.
//!
//! ```
//! use valkyr_core::{Engine, Config, Event, Frame, Vec3};
//!
//! let mut engine = Engine::new(Config::default());
//! for i in 0..100u64 {
//!     // A player that covers 1 m every 50 ms: 20 m/s, far above 7 m/s.
//!     let frame = Frame {
//!         player: 7, seq: i, client_time_ms: i * 50, server_time_ms: i * 50 + 30,
//!         position: Vec3::new(i as f64, 0.0, 0.0), yaw: 0.0, pitch: 0.0,
//!         on_ground: true, jump: false,
//!     };
//!     for verdict in engine.ingest(&Event::Frame(frame)) {
//!         for flag in &verdict.flags {
//!             println!("{}: {}", flag.rule, flag.summary);
//!         }
//!     }
//! }
//! assert!(engine.trust(7, 5000).probability > 0.1);
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod account;
pub mod aim;
pub mod combat;
pub mod config;
pub mod economy;
pub mod engine;
pub mod evasion;
pub mod event;
pub mod flag;
pub mod info;
pub mod learning;
pub mod math;
pub mod model;
pub mod movement;
pub mod network;
pub mod replay;
pub mod review;
pub mod seq;
pub mod state;
pub mod stats;
pub mod trust;
pub mod visibility;

pub use config::Config;
pub use engine::{CustomRule, Engine, MatchReport};
pub use event::{
    AbilityUse, Bone, ClientReport, Decoy, EconomyChange, Event, Frame, ItemAction, ItemEvent,
    MatchEnd, PlayerId, Profile, Shot, SoundEvent, Spawn, StateReport, World,
};
pub use flag::{Action, Category, Evidence, Flag, Verdict};
pub use math::{Aabb, Vec3};
pub use replay::Recording;
pub use trust::{EvidenceBundle, Policy, TrustLedger, TrustReport};

/// Crate version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
