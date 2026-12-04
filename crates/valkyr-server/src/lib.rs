//! # valkyr-server
//!
//! The standalone valkyr service. Game servers that are not written in Rust,
//! or that prefer to keep detection out of process, send telemetry to this
//! service over a small HTTP JSON API and get verdicts back. It adds what a
//! single [`valkyr_core::Engine`] does not have on its own:
//!
//! * one engine per match plus a global [`valkyr_core::TrustLedger`], so
//!   trust persists across matches;
//! * bearer key authentication with roles (`ingest`, `read`, `review`,
//!   `moderator`, `admin`), per key rate limits and idempotency keys;
//! * moderation: scoped bans with evidence, ban waves, appeals, warnings,
//!   kicks and account linking ([`moderation`]);
//! * Ed25519 signed guard signals ([`guard`]) and a live event stream
//!   ([`stream`]);
//! * verdict history per player and an enforcement action queue with a
//!   cursor, for game servers that poll;
//! * client heartbeat sessions verified with
//!   [`valkyr_client::protocol::SessionVerifier`];
//! * a community review jury on top of [`valkyr_core::review::ReviewBoard`],
//!   with a small web page at `/review`;
//! * signed webhooks (HMAC-SHA256, see [`signature`]) delivered with retries;
//! * Prometheus metrics, an append only audit log and a [`storage`] layer
//!   (SQLite by default, PostgreSQL, or JSON files) with embedded
//!   migrations.
//!
//! The HTTP contract is documented in `docs/openapi.json` at the repository
//! root. Start a server from code:
//!
//! ```no_run
//! let config = valkyr_server::ServerConfig::from_toml(r#"
//!     [server]
//!     bind = "127.0.0.1:7420"
//!     [[keys]]
//!     name = "game"
//!     key = "change-me-to-a-long-random-key"
//!     roles = ["ingest", "read"]
//! "#).unwrap();
//! let running = valkyr_server::start(config).unwrap();
//! println!("listening on {}", running.addr());
//! running.wait();
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod api;
pub mod audit;
pub mod auth;
pub mod cli;
pub mod config;
pub mod guard;
pub mod hex;
pub mod http_client;
pub mod limits;
pub mod metrics;
pub mod moderation;
pub mod server;
pub mod signature;
pub mod state;
pub mod storage;
pub mod stream;
pub mod types;
pub mod ui;
pub mod webhook;

pub use config::{ConfigError, ServerConfig};
pub use server::{start, start_with_clock, Running, StartError};
pub use signature::{sign_header, verify_signature, SignatureError};
pub use state::{App, Clock};

/// Crate version, reported by `/v1/health`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Milliseconds since the Unix epoch on the local wall clock.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
