//! # valkyr-agent
//!
//! The local valkyr service. It runs as a system service (Windows service,
//! systemd unit, launchd daemon) and is the only component allowed to
//! control the tier 3 kernel sensor. It:
//!
//! * answers games through [`valkyr_ipc`]: decides admission with
//!   [`valkyr_tiers::admit`], arms the sensor for the game's process, and
//!   builds the [`valkyr_tiers::TierStatement`] for each heartbeat from
//!   batches it verified against the pinned sensor key;
//! * starts the sensor only while a protected game runs and stops it when
//!   the game exits, so nothing runs in the kernel at any other time;
//! * installs the sensor only after the player accepted the consent
//!   screen, and removes it in one step when the player withdraws;
//! * serves status, history, privacy and logs to the companion app.
//!
//! The agent never sends anything over the network. Games send their own
//! heartbeats and tier statements to their own servers.

#![deny(unsafe_code)]
#![deny(missing_docs)]

pub mod agent;
pub mod config;
pub mod demo;
pub mod privacy;
pub mod sensor;
pub mod server;
pub mod store;
pub mod verify;

/// Agent name and version reported over IPC.
pub const AGENT: &str = concat!("valkyr-agent ", env!("CARGO_PKG_VERSION"));

/// Seconds since the Unix epoch.
pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
