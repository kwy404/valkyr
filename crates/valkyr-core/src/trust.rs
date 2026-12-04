//! Trust and policy: Bayesian evidence aggregation per player.
//!
//! Every player starts at a prior probability of cheating. Each flag adds a
//! log likelihood ratio (how much more likely the flag is for a cheater than
//! for an honest player) scaled by its severity. Evidence decays with a half
//! life, repeated flags of one rule saturate, and enforcing actions need
//! evidence from several distinct rules. The posterior picks an action from
//! the policy the game configured. There is no automatic permanent ban unless
//! the game sets one explicitly.
//!
//! Correlated detectors are grouped (see [`EvidenceGroup`]): the learned
//! aim signals (`aim.model`, `aim.seq`, `stats.outlier`, `aim.outlier`,
//! `aim.reaction`) all measure the same engagements, so their evidence is
//! combined as "strongest signal plus a discounted share of the others"
//! and capped before it enters the posterior, and a group counts as one
//! independent source for enforcement. Every report and verdict carries an
//! [`Explanation`]: the log odds each rule and each group contributed.

use crate::event::PlayerId;
use crate::flag::{Action, Flag, Verdict};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Probability thresholds for each action. `None` disables the action.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Policy {
    /// Keep evidence.
    pub log: Option<f64>,
    /// Send to review.
    pub review: Option<f64>,
    /// Shadow queue.
    pub shadow_queue: Option<f64>,
    /// Kick from the match.
    pub kick: Option<f64>,
    /// Temporary restriction.
    pub restrict: Option<f64>,
    /// Length of a restriction in minutes.
    pub restrict_minutes: u64,
    /// Permanent ban. Off by default and discouraged without human review.
    pub ban: Option<f64>,
    /// Distinct rules needed before kick, restrict or ban.
    pub min_rules_for_enforcement: usize,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            log: Some(0.10),
            review: Some(0.60),
            shadow_queue: Some(0.85),
            kick: Some(0.97),
            restrict: Some(0.995),
            restrict_minutes: 24 * 60,
            ban: None,
            min_rules_for_enforcement: 2,
        }
    }
}

/// Trust configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrustConfig {
    /// Prior probability that a random player cheats.
    pub prior: f64,
    /// Half life of evidence in ms.
    pub half_life_ms: u64,
    /// Log likelihood ratio for rules without an entry in `rule_llr`.
    pub default_llr: f64,
    /// Log likelihood ratio per rule id.
    pub rule_llr: BTreeMap<String, f64>,
    /// Evidence of one rule saturates at this many times its ratio.
    pub rule_cap: f64,
    /// Flags kept per player for evidence bundles.
    pub evidence_capacity: usize,
    /// Action policy.
    pub policy: Policy,
    /// Groups of correlated rules whose evidence is combined and capped.
    /// A rule belongs to the first group that lists it.
    pub groups: Vec<EvidenceGroup>,
}

/// Rules whose evidence is correlated (they look at the same behavior).
/// Their log likelihood ratios are combined as the largest one plus
/// `discount` times the others, capped at `cap`, before they are added to
/// the posterior; the group counts as one source for enforcement.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvidenceGroup {
    /// Group name shown in explanations.
    pub name: String,
    /// Rule ids in the group.
    pub rules: Vec<String>,
    /// Largest total log likelihood ratio of the group.
    pub cap: f64,
    /// Weight of every member after the strongest, 0 to 1.
    pub discount: f64,
}

/// Default groups: the learned and statistical aim signals, and the weak
/// account level signals.
pub fn default_groups() -> Vec<EvidenceGroup> {
    let g = |name: &str, rules: &[&str], cap: f64, discount: f64| EvidenceGroup {
        name: name.into(),
        rules: rules.iter().map(|r| r.to_string()).collect(),
        cap,
        discount,
    };
    vec![
        g(
            "aim_learned",
            &[
                "aim.model",
                "aim.seq",
                "stats.outlier",
                "aim.outlier",
                "aim.reaction",
            ],
            4.5,
            0.5,
        ),
        g(
            "account",
            &[
                "account.smurf",
                "account.alt",
                "account.linked",
                "account.evasion",
            ],
            1.5,
            0.5,
        ),
    ]
}

/// Default log likelihood ratios, from strong (impossible physics) to weak
/// (hints that honest players can trigger).
pub fn default_rule_llr() -> BTreeMap<String, f64> {
    [
        ("movement.teleport", 2.0),
        ("movement.noclip", 2.2),
        ("movement.speed", 1.6),
        ("movement.fly", 2.2),
        ("movement.jump", 1.5),
        ("movement.ground_spoof", 0.8),
        ("movement.bhop", 1.6),
        ("movement.invalid", 2.0),
        ("view.pitch", 3.0),
        ("view.spin", 2.5),
        ("combat.fire_rate", 2.2),
        ("combat.cooldown", 2.0),
        ("combat.hit_invalid", 1.2),
        ("combat.range", 1.5),
        ("combat.through_wall", 1.2),
        ("combat.silent_aim", 1.8),
        ("aim.snap", 2.0),
        ("aim.trigger", 2.5),
        ("aim.reaction", 2.0),
        ("aim.model", 2.5),
        ("aim.seq", 2.0),
        ("aim.outlier", 1.2),
        ("stats.outlier", 1.2),
        ("info.wallhack", 2.6),
        ("info.decoy", 3.5),
        ("network.replay", 1.6),
        ("network.rate", 1.0),
        ("network.timescale", 2.5),
        ("network.clock_regress", 0.6),
        ("network.fake_lag", 2.0),
        ("network.macro", 1.5),
        ("economy.desync", 1.5),
        ("economy.negative", 1.5),
        ("economy.ceiling", 1.5),
        ("economy.gain", 2.0),
        ("economy.rate", 1.8),
        ("economy.dupe", 2.5),
        ("account.smurf", 0.5),
        ("account.alt", 0.3),
        ("account.linked", 0.7),
        ("account.evasion", 0.4),
        ("client.problem", 1.0),
        ("client.signal", 0.4),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

impl Default for TrustConfig {
    fn default() -> Self {
        TrustConfig {
            prior: 0.02,
            half_life_ms: 30 * 60 * 1000,
            default_llr: 1.0,
            rule_llr: default_rule_llr(),
            rule_cap: 3.0,
            evidence_capacity: 256,
            policy: Policy::default(),
            groups: default_groups(),
        }
    }
}

/// Accumulated evidence for one rule.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RuleEvidence {
    /// Decayed log likelihood ratio contributed.
    pub llr: f64,
    /// Number of flags.
    pub count: u32,
    /// Time of the last flag.
    pub last_ms: u64,
}

/// Per player trust record.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerTrust {
    /// Evidence per rule id.
    pub rules: BTreeMap<String, RuleEvidence>,
    /// Time evidence was last decayed.
    pub updated_ms: u64,
    /// Recent flags, newest last.
    pub flags: VecDeque<Flag>,
    /// Total flags ever recorded.
    pub total_flags: u64,
}

/// Summary of a player's standing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrustReport {
    /// Player.
    pub player: PlayerId,
    /// Posterior probability of cheating.
    pub probability: f64,
    /// Trust score, 100 means fully trusted.
    pub trust: f64,
    /// Action the policy picks now.
    pub action: Action,
    /// Why.
    pub reason: String,
    /// Evidence per rule, strongest first.
    pub rules: Vec<(String, RuleEvidence)>,
    /// Total flags recorded.
    pub total_flags: u64,
    /// How much log odds every rule and group contributed.
    #[serde(default)]
    pub explain: Explanation,
}

/// Contribution of one rule to the posterior.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SignalContribution {
    /// Rule id.
    pub rule: String,
    /// Group the rule belongs to, if any.
    pub group: Option<String>,
    /// Decayed log likelihood ratio the rule accumulated on its own.
    pub raw_llr: f64,
    /// Log odds it adds to the posterior after its group was combined.
    pub applied_llr: f64,
    /// Flags of the rule.
    pub count: u32,
}

/// Contribution of one group of correlated rules.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GroupContribution {
    /// Group name.
    pub group: String,
    /// Sum of the members' own log likelihood ratios.
    pub raw_llr: f64,
    /// Combined value added to the posterior.
    pub applied_llr: f64,
    /// Cap of the group.
    pub cap: f64,
    /// Members with evidence, strongest first.
    pub rules: Vec<String>,
}

/// Per signal explanation of a posterior: `log_odds = prior_log_odds +
/// sum(applied_llr)` over the contributions.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Explanation {
    /// Log odds of the prior.
    pub prior_log_odds: f64,
    /// Log odds of the posterior.
    pub log_odds: f64,
    /// Per rule contributions, largest applied value first.
    pub contributions: Vec<SignalContribution>,
    /// Per group contributions, largest applied value first.
    pub groups: Vec<GroupContribution>,
    /// Independent sources with at least 0.5 log odds (a group counts
    /// once); enforcing actions need `min_rules_for_enforcement` of them.
    pub independent_sources: usize,
}

/// Combines decayed per rule evidence with the groups. Returns the
/// explanation (its `prior_log_odds` and `log_odds` are filled in).
pub fn explain(config: &TrustConfig, rules: &[(String, RuleEvidence)]) -> Explanation {
    let group_of = |rule: &str| {
        config
            .groups
            .iter()
            .position(|g| g.rules.iter().any(|r| r == rule))
    };
    let mut contributions: Vec<SignalContribution> = rules
        .iter()
        .map(|(name, r)| SignalContribution {
            rule: name.clone(),
            group: group_of(name).map(|g| config.groups[g].name.clone()),
            raw_llr: r.llr,
            applied_llr: r.llr,
            count: r.count,
        })
        .collect();
    let mut groups = Vec::new();
    let mut sources = 0;
    for (gi, g) in config.groups.iter().enumerate() {
        let mut idx: Vec<usize> = (0..contributions.len())
            .filter(|i| group_of(&contributions[*i].rule) == Some(gi))
            .collect();
        if idx.is_empty() {
            continue;
        }
        idx.sort_by(|a, b| {
            contributions[*b]
                .raw_llr
                .total_cmp(&contributions[*a].raw_llr)
                .then_with(|| contributions[*a].rule.cmp(&contributions[*b].rule))
        });
        let raw: f64 = idx.iter().map(|i| contributions[*i].raw_llr).sum();
        let top = contributions[idx[0]].raw_llr;
        let combined = (top + g.discount.clamp(0.0, 1.0) * (raw - top)).min(g.cap.max(0.0));
        let k = if raw.abs() > 1e-12 {
            combined / raw
        } else {
            0.0
        };
        for i in &idx {
            contributions[*i].applied_llr = contributions[*i].raw_llr * k;
        }
        if combined >= 0.5 {
            sources += 1;
        }
        groups.push(GroupContribution {
            group: g.name.clone(),
            raw_llr: raw,
            applied_llr: combined,
            cap: g.cap,
            rules: idx.iter().map(|i| contributions[*i].rule.clone()).collect(),
        });
    }
    sources += contributions
        .iter()
        .filter(|c| c.group.is_none() && c.applied_llr >= 0.5)
        .count();
    contributions.sort_by(|a, b| {
        b.applied_llr
            .total_cmp(&a.applied_llr)
            .then_with(|| a.rule.cmp(&b.rule))
    });
    groups.sort_by(|a, b| {
        b.applied_llr
            .total_cmp(&a.applied_llr)
            .then_with(|| a.group.cmp(&b.group))
    });
    let prior = logit(config.prior);
    let total: f64 = contributions.iter().map(|c| c.applied_llr).sum();
    Explanation {
        prior_log_odds: prior,
        log_odds: prior + total,
        contributions,
        groups,
        independent_sources: sources,
    }
}

/// Everything a reviewer or the player needs to understand a decision.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvidenceBundle {
    /// Bundle format id.
    pub format: String,
    /// Player.
    pub player: PlayerId,
    /// When the bundle was produced.
    pub generated_ms: u64,
    /// Standing at that time.
    pub report: TrustReport,
    /// Prior used.
    pub prior: f64,
    /// Policy used.
    pub policy: Policy,
    /// Every recent flag with its evidence.
    pub flags: Vec<Flag>,
    /// Optional reference to a replay file for this player.
    pub replay_ref: Option<String>,
}

/// Trust ledger for many players.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TrustLedger {
    /// Configuration.
    pub config: TrustConfig,
    /// Records per player.
    pub players: BTreeMap<PlayerId, PlayerTrust>,
}

fn logit(p: f64) -> f64 {
    let p = p.clamp(1e-9, 1.0 - 1e-9);
    (p / (1.0 - p)).ln()
}

impl TrustLedger {
    /// New ledger.
    pub fn new(config: TrustConfig) -> Self {
        TrustLedger {
            config,
            players: BTreeMap::new(),
        }
    }

    fn decay(&mut self, player: PlayerId, now: u64) {
        let hl = self.config.half_life_ms.max(1) as f64;
        if let Some(pt) = self.players.get_mut(&player) {
            let dt = now.saturating_sub(pt.updated_ms) as f64;
            if dt > 0.0 {
                let k = 0.5f64.powf(dt / hl);
                for r in pt.rules.values_mut() {
                    r.llr *= k;
                }
                pt.updated_ms = now;
            }
        }
    }

    /// Records flags for one player and returns the resulting verdict.
    pub fn record(&mut self, player: PlayerId, now: u64, flags: Vec<Flag>) -> Verdict {
        self.decay(player, now);
        let cap = self.config.rule_cap;
        let capacity = self.config.evidence_capacity;
        let llrs: Vec<f64> = flags
            .iter()
            .map(|f| {
                self.config
                    .rule_llr
                    .get(&f.rule)
                    .copied()
                    .unwrap_or(self.config.default_llr)
            })
            .collect();
        let pt = self.players.entry(player).or_default();
        pt.updated_ms = now;
        for (f, base) in flags.iter().zip(llrs) {
            let r = pt.rules.entry(f.rule.clone()).or_default();
            r.llr = (r.llr + base * (0.4 + 0.6 * f.severity)).min(base * cap);
            r.count += 1;
            r.last_ms = f.server_time_ms;
            pt.flags.push_back(f.clone());
            pt.total_flags += 1;
            while pt.flags.len() > capacity {
                pt.flags.pop_front();
            }
        }
        let report = self.report(player, now);
        Verdict {
            player,
            server_time_ms: now,
            flags,
            probability: report.probability,
            trust: report.trust,
            action: report.action,
            reason: report.reason,
            explain: report.explain,
        }
    }

    /// Current standing of a player (decayed to `now`, without mutation).
    pub fn report(&self, player: PlayerId, now: u64) -> TrustReport {
        let hl = self.config.half_life_ms.max(1) as f64;
        let mut rules: Vec<(String, RuleEvidence)> = Vec::new();
        let mut total = 0;
        if let Some(pt) = self.players.get(&player) {
            let k = 0.5f64.powf(now.saturating_sub(pt.updated_ms) as f64 / hl);
            for (name, r) in &pt.rules {
                let mut r = r.clone();
                r.llr *= k;
                rules.push((name.clone(), r));
            }
            total = pt.total_flags;
        }
        rules.sort_by(|a, b| b.1.llr.total_cmp(&a.1.llr));
        let ex = explain(&self.config, &rules);
        let probability = 1.0 / (1.0 + (-ex.log_odds).exp());
        let distinct = ex.independent_sources;
        let (action, reason) = self.choose(probability, distinct, &rules);
        TrustReport {
            player,
            probability,
            trust: (100.0 * (1.0 - probability)).clamp(0.0, 100.0),
            action,
            reason,
            rules,
            total_flags: total,
            explain: ex,
        }
    }

    fn choose(
        &self,
        p: f64,
        distinct: usize,
        rules: &[(String, RuleEvidence)],
    ) -> (Action, String) {
        let pol = &self.config.policy;
        let ok = |th: Option<f64>| th.is_some_and(|t| p >= t);
        let enforce = distinct >= pol.min_rules_for_enforcement;
        let top: Vec<&str> = rules.iter().take(3).map(|r| r.0.as_str()).collect();
        let why = |a: &str| {
            format!(
                "{}: probability {:.3} from {} rule(s) ({})",
                a,
                p,
                distinct,
                if top.is_empty() {
                    "none".to_string()
                } else {
                    top.join(", ")
                }
            )
        };
        if enforce && ok(pol.ban) {
            return (Action::Ban, why("ban"));
        }
        if enforce && ok(pol.restrict) {
            return (
                Action::Restrict,
                why(&format!("restrict for {} min", pol.restrict_minutes)),
            );
        }
        if enforce && ok(pol.kick) {
            return (Action::Kick, why("kick"));
        }
        if ok(pol.shadow_queue) {
            return (Action::ShadowQueue, why("shadow queue"));
        }
        if ok(pol.review) {
            return (Action::Review, why("review"));
        }
        if ok(pol.log) {
            return (Action::Log, why("log"));
        }
        (Action::None, why("no action"))
    }

    /// Builds an appeal friendly evidence bundle.
    pub fn bundle(&self, player: PlayerId, now: u64, replay_ref: Option<String>) -> EvidenceBundle {
        EvidenceBundle {
            format: "valkyr-evidence-v1".into(),
            player,
            generated_ms: now,
            report: self.report(player, now),
            prior: self.config.prior,
            policy: self.config.policy.clone(),
            flags: self
                .players
                .get(&player)
                .map(|p| p.flags.iter().cloned().collect())
                .unwrap_or_default(),
            replay_ref,
        }
    }

    /// Clears a player's record (for example after a successful appeal).
    pub fn clear(&mut self, player: PlayerId) {
        self.players.remove(&player);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flag::Category;

    fn flag(rule: &str, t: u64) -> Flag {
        Flag::new(rule, Category::Movement, 1, t, 1.0, "x".into(), vec![])
    }

    #[test]
    fn one_rule_cannot_enforce_and_evidence_decays() {
        let mut l = TrustLedger::default();
        let mut v = l.record(1, 0, vec![flag("movement.speed", 0)]);
        assert!(v.action <= Action::Review);
        for i in 1..20 {
            v = l.record(1, i, vec![flag("movement.speed", i)]);
        }
        // Saturated single rule: never past shadow queue.
        assert!(v.action <= Action::ShadowQueue, "{:?}", v);
        v = l.record(
            1,
            30,
            vec![flag("network.timescale", 30), flag("view.pitch", 30)],
        );
        assert!(v.action >= Action::Kick, "{:?}", v);
        assert_ne!(v.action, Action::Ban);
        let later = l.report(1, 10 * 3_600_000);
        assert_eq!(later.action, Action::None);
        let b = l.bundle(1, 31, None);
        assert_eq!(b.flags.len(), 22);
    }

    fn aim_flag(rule: &str, t: u64) -> Flag {
        Flag::new(rule, Category::Aim, 1, t, 1.0, "x".into(), vec![])
    }

    #[test]
    fn correlated_aim_signals_are_capped_and_count_once() {
        let mut l = TrustLedger::default();
        let mut v = l.record(1, 0, vec![]);
        for i in 0..10 {
            v = l.record(
                1,
                i,
                vec![
                    aim_flag("aim.model", i),
                    aim_flag("aim.seq", i),
                    aim_flag("stats.outlier", i),
                ],
            );
        }
        let ex = &v.explain;
        let g = ex.groups.iter().find(|g| g.group == "aim_learned").unwrap();
        // 7.5 + 6.0 + 3.6 of raw evidence, combined and capped at 4.5.
        assert!(g.raw_llr > 17.0, "{:?}", g);
        assert!((g.applied_llr - 4.5).abs() < 1e-9);
        assert_eq!(g.rules[0], "aim.model");
        assert_eq!(ex.independent_sources, 1);
        // Explanations add up to the posterior.
        let sum: f64 = ex.contributions.iter().map(|c| c.applied_llr).sum();
        assert!((ex.prior_log_odds + sum - ex.log_odds).abs() < 1e-9);
        assert!((1.0 / (1.0 + (-ex.log_odds).exp()) - v.probability).abs() < 1e-12);
        // Learned signals alone may reach review but never enforcement.
        assert!(
            v.action >= Action::Review && v.action < Action::Kick,
            "{:?}",
            v
        );
        // An independent rule (snaps) is a second source.
        for i in 10..14 {
            v = l.record(1, i, vec![aim_flag("aim.snap", i)]);
        }
        assert_eq!(v.explain.independent_sources, 2);
        assert!(v.action >= Action::Kick, "{:?}", v.reason);
        let rep = l.report(1, 20);
        assert_eq!(rep.explain, l.report(1, 20).explain);
        let c = rep
            .explain
            .contributions
            .iter()
            .find(|c| c.rule == "aim.seq")
            .unwrap();
        assert_eq!(c.group.as_deref(), Some("aim_learned"));
        assert!(c.applied_llr < c.raw_llr);
    }

    #[test]
    fn groups_can_be_turned_off() {
        let cfg = TrustConfig {
            groups: vec![],
            ..TrustConfig::default()
        };
        let mut l = TrustLedger::new(cfg);
        let v = l.record(1, 0, vec![aim_flag("aim.model", 0), aim_flag("aim.seq", 0)]);
        assert!(v.explain.groups.is_empty());
        assert_eq!(v.explain.independent_sources, 2);
        let old: TrustConfig = serde_json::from_str(r#"{"prior":0.05}"#).unwrap();
        assert_eq!(old.groups, default_groups());
    }
}
