//! Feeds simulated matches into a valkyr-core engine and records, per
//! player, what the engine concluded and when.

use crate::profile::Role;
use crate::sim::MatchData;
use std::collections::BTreeMap;
use valkyr_core::{Action, Engine, MatchReport, Verdict};

/// What happened to one player in one match.
#[derive(Clone, Debug)]
pub struct PlayerResult {
    /// Engine id.
    pub id: u64,
    /// Ground truth.
    pub role: Role,
    /// Server time the cheat started.
    pub cheat_start_ms: Option<u64>,
    /// First verdict with any flag.
    pub first_flag_ms: Option<u64>,
    /// First verdict with an action of Review or more.
    pub first_review_ms: Option<u64>,
    /// Strongest action seen.
    pub max_action: Action,
    /// Flags per rule.
    pub rules: BTreeMap<String, u32>,
    /// End of match report.
    pub report: Option<MatchReport>,
    /// Mean one way latency of the player.
    pub latency_ms: f64,
}

impl PlayerResult {
    /// Reached Review or more.
    pub fn reviewed(&self) -> bool {
        self.first_review_ms.is_some()
    }
    /// Got any flag.
    pub fn flagged(&self) -> bool {
        self.first_flag_ms.is_some()
    }
    /// Seconds from cheat start (or match start) to Review.
    pub fn ttd_s(&self, match_start_ms: u64) -> Option<f64> {
        let start = self.cheat_start_ms.unwrap_or(match_start_ms);
        self.first_review_ms
            .map(|t| t.saturating_sub(start) as f64 / 1000.0)
    }
    /// Sum of evidence (log likelihood ratio) of rules with a prefix.
    pub fn llr(&self, prefixes: &[&str]) -> f64 {
        self.report.as_ref().map_or(0.0, |r| {
            r.trust
                .rules
                .iter()
                .filter(|(k, _)| prefixes.iter().any(|p| k.starts_with(p)))
                .map(|(_, e)| e.llr)
                .sum()
        })
    }
}

/// Runs every event of a match through the engine. When `log` is given,
/// every verdict is appended to it.
pub fn run_match(
    engine: &mut Engine,
    data: &MatchData,
    mut log: Option<&mut Vec<Verdict>>,
) -> Vec<PlayerResult> {
    let mut res: Vec<PlayerResult> = data
        .players
        .iter()
        .map(|m| PlayerResult {
            id: m.id,
            role: m.role,
            cheat_start_ms: m.cheat_start_ms,
            first_flag_ms: None,
            first_review_ms: None,
            max_action: Action::None,
            rules: BTreeMap::new(),
            report: None,
            latency_ms: m.latency_ms,
        })
        .collect();
    let index: BTreeMap<u64, usize> = res.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
    for ev in &data.events {
        let verdicts = engine.ingest(ev);
        for v in verdicts {
            if let Some(&k) = index.get(&v.player) {
                let r = &mut res[k];
                if !v.flags.is_empty() && r.first_flag_ms.is_none() {
                    r.first_flag_ms = Some(v.server_time_ms);
                }
                if v.action >= Action::Review && r.first_review_ms.is_none() {
                    r.first_review_ms = Some(v.server_time_ms);
                }
                r.max_action = r.max_action.max(v.action);
                for f in &v.flags {
                    *r.rules.entry(f.rule.clone()).or_insert(0) += 1;
                }
            }
            if let Some(l) = log.as_deref_mut() {
                l.push(v);
            }
        }
    }
    for rep in engine.match_reports() {
        if let Some(&k) = index.get(&rep.player) {
            res[k].report = Some(rep.clone());
        }
    }
    res
}
