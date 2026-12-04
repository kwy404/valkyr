//! Flags and verdicts: the explainable output of the engine.

use crate::event::PlayerId;
use serde::{Deserialize, Serialize};

/// Detector family a rule belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    /// Position and physics.
    Movement,
    /// View angles that no input device produces.
    View,
    /// Fire rate, cooldowns and hit validation.
    Combat,
    /// Aim behavior.
    Aim,
    /// Information advantage (wallhack, radar, ESP).
    Information,
    /// Packets, clocks and timing.
    Network,
    /// Resources and item invariants.
    Economy,
    /// Account level signals.
    Account,
    /// Signals reported by the client SDK.
    Client,
    /// Rules registered by the game.
    Custom,
}

/// One measured quantity behind a flag.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Evidence {
    /// What was measured.
    pub name: String,
    /// Observed value.
    pub observed: f64,
    /// The limit it was compared to, if the rule uses one.
    pub limit: Option<f64>,
    /// Unit of both numbers.
    pub unit: String,
}

impl Evidence {
    /// Evidence compared against a limit.
    pub fn new(name: &str, observed: f64, limit: f64, unit: &str) -> Self {
        Evidence {
            name: name.into(),
            observed,
            limit: Some(limit),
            unit: unit.into(),
        }
    }
    /// Evidence without a limit (context).
    pub fn info(name: &str, observed: f64, unit: &str) -> Self {
        Evidence {
            name: name.into(),
            observed,
            limit: None,
            unit: unit.into(),
        }
    }
}

/// A single rule that fired, with everything needed to explain it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flag {
    /// Stable rule id, for example `movement.speed`.
    pub rule: String,
    /// Detector family.
    pub category: Category,
    /// Player the flag is about.
    pub player: PlayerId,
    /// Server time when the rule fired.
    pub server_time_ms: u64,
    /// How far past the limit, mapped to 0..1.
    pub severity: f64,
    /// One line, human readable explanation.
    pub summary: String,
    /// The numbers behind the decision.
    pub evidence: Vec<Evidence>,
}

impl Flag {
    /// Builds a flag. Severity is clamped to 0..1.
    pub fn new(
        rule: &str,
        category: Category,
        player: PlayerId,
        server_time_ms: u64,
        severity: f64,
        summary: String,
        evidence: Vec<Evidence>,
    ) -> Self {
        let severity = if severity.is_finite() {
            severity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        Flag {
            rule: rule.into(),
            category,
            player,
            server_time_ms,
            severity,
            summary,
            evidence,
        }
    }
}

/// Maps "how far past the limit" to a severity in 0..1. `ratio` is
/// observed / limit; a ratio of 1 maps to 0.25 and `full` maps to 1.
pub fn severity_from_ratio(ratio: f64, full: f64) -> f64 {
    if !ratio.is_finite() {
        return 1.0;
    }
    if ratio <= 1.0 {
        return 0.25;
    }
    (0.25 + 0.75 * (ratio - 1.0) / (full - 1.0).max(1e-9)).clamp(0.25, 1.0)
}

/// What the game should do, chosen by the trust policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Nothing to do.
    None,
    /// Keep the evidence, no player facing effect.
    Log,
    /// Queue the evidence for human or community review.
    Review,
    /// Match this player with other suspected players.
    ShadowQueue,
    /// Remove the player from the current match.
    Kick,
    /// Temporary restriction (for example from ranked play).
    Restrict,
    /// Permanent ban. Never chosen unless the game configures it.
    Ban,
}

/// The output of one ingest call when at least one rule fired.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Verdict {
    /// Player.
    pub player: PlayerId,
    /// Server time.
    pub server_time_ms: u64,
    /// Rules that fired on this event.
    pub flags: Vec<Flag>,
    /// Posterior probability that the player cheats, 0..1.
    pub probability: f64,
    /// Trust score shown to operators, 0..100 (100 means fully trusted).
    pub trust: f64,
    /// Action chosen by the policy.
    pub action: Action,
    /// Why this action was chosen.
    pub reason: String,
    /// How much log odds every rule and group contributed.
    #[serde(default)]
    pub explain: crate::trust::Explanation,
}
