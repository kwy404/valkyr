//! Deterministic simulation of honest and cheating players used to evaluate
//! valkyr.
//!
//! The simulator plays matches on a small arena with walls, crates and
//! corridors. Honest players aim with a human motor model (minimum jerk
//! submovements, overshoot and corrections, log normal reaction times, motor
//! noise and mouse quantization); cheaters replace parts of that pipeline. A
//! simulated game server turns everything into valkyr-core events, with
//! latency, jitter, loss and lag spikes, and an engine judges them.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod arena;
pub mod eval;
pub mod profile;
pub mod report;
pub mod rng;
pub mod run;
pub mod sim;

/// Runs `matches` seeded mixed matches of 60 s (7 honest players and 3
/// cheaters each) and returns a plain text table of detection and false
/// positive rates.
pub fn quick_report(seed: u64, matches: usize) -> String {
    report::quick(seed, matches)
}
