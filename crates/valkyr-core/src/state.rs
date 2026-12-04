//! Server truth state checks.
//!
//! Memory editors and trainers change values inside the client process:
//! health, ammo, movement speed, cooldown timers, currency. The game server
//! holds the real values, so an edited client shows up server side as a
//! claim that disagrees with the server's own state, or as a value no legal
//! play can reach. The game forwards such claims as
//! [`StateReport`](crate::event::StateReport) events
//! (`{"type":"state",...}`) and two rules check them:
//!
//! * `state.mismatch`: the value the client claims differs from the server
//!   truth by more than the tolerance, repeatedly within a time window. A
//!   single disagreement is ignored because latency and prediction produce
//!   short lived differences in honest clients.
//! * `state.bounds`: a claimed or stored value lies outside the declared
//!   bounds (for example health above its maximum, a negative cooldown or a
//!   non finite number).
//!
//! Flags use the [`Category::Economy`] family (resources and invariants).

use crate::event::StateReport;
use crate::flag::{severity_from_ratio, Category, Evidence, Flag};
use crate::trust::TrustConfig;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Declared limits for one state key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StateRule {
    /// State key, for example `health` or `cooldown.dash`.
    pub key: String,
    /// Lowest legal value.
    #[serde(default)]
    pub min: Option<f64>,
    /// Highest legal value.
    #[serde(default)]
    pub max: Option<f64>,
    /// Absolute tolerance between claim and truth (overrides the default).
    #[serde(default)]
    pub tolerance: Option<f64>,
    /// Relative tolerance as a share of the server value (overrides the
    /// default).
    #[serde(default)]
    pub relative_tolerance: Option<f64>,
}

/// State check configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StateConfig {
    /// Run the checks at all.
    pub enabled: bool,
    /// Default absolute tolerance between a claim and the server truth.
    pub tolerance: f64,
    /// Default relative tolerance (share of the server value). The larger
    /// of the absolute and relative tolerance applies.
    pub relative_tolerance: f64,
    /// Disagreements on one key within `window_ms` before `state.mismatch`
    /// fires.
    pub mismatches_to_flag: u32,
    /// Window for counting disagreements.
    pub window_ms: u64,
    /// Per key limits and tolerances.
    pub rules: Vec<StateRule>,
}

impl Default for StateConfig {
    fn default() -> Self {
        StateConfig {
            enabled: true,
            tolerance: 0.5,
            relative_tolerance: 0.02,
            mismatches_to_flag: 3,
            window_ms: 10_000,
            rules: Vec::new(),
        }
    }
}

/// Default log likelihood ratios of the state rules. Bounds violations are
/// strong (no honest client reaches them), mismatches a little weaker.
pub const STATE_RULE_LLR: [(&str, f64); 2] = [("state.mismatch", 1.4), ("state.bounds", 2.0)];

/// Adds the default weights of the state rules to a trust configuration,
/// keeping any value the operator set explicitly.
pub fn with_default_llr(mut cfg: TrustConfig) -> TrustConfig {
    for (rule, llr) in STATE_RULE_LLR {
        cfg.rule_llr.entry(rule.to_string()).or_insert(llr);
    }
    cfg
}

/// Per player state check memory.
#[derive(Clone, Debug, Default)]
pub struct StateTracker {
    mismatches: BTreeMap<String, VecDeque<u64>>,
}

impl StateTracker {
    /// Disagreements currently counted for a key.
    pub fn pending(&self, key: &str) -> usize {
        self.mismatches.get(key).map_or(0, VecDeque::len)
    }
}

/// Checks one state report and pushes flags.
pub fn check(cfg: &StateConfig, st: &mut StateTracker, r: &StateReport, out: &mut Vec<Flag>) {
    if !cfg.enabled {
        return;
    }
    let rule = cfg.rules.iter().find(|x| x.key == r.key);
    let lo = r.min.or(rule.and_then(|x| x.min));
    let hi = r.max.or(rule.and_then(|x| x.max));
    let t = r.server_time_ms;
    for (who, value) in [("client", r.client_value), ("server", r.server_value)] {
        let Some(v) = value else { continue };
        let (bad, limit, overshoot) = if !v.is_finite() {
            (true, f64::NAN, f64::INFINITY)
        } else if let Some(l) = lo.filter(|l| v < *l) {
            (true, l, l - v)
        } else if let Some(h) = hi.filter(|h| v > *h) {
            (true, h, v - h)
        } else {
            (false, 0.0, 0.0)
        };
        if !bad {
            continue;
        }
        let span = match (lo, hi) {
            (Some(l), Some(h)) if h > l => h - l,
            _ => limit.abs().max(1.0),
        };
        let severity = 0.6 + 0.4 * (overshoot / span).min(1.0);
        out.push(Flag::new(
            "state.bounds",
            Category::Economy,
            r.player,
            t,
            severity,
            format!(
                "{} value of {} is {}, outside the declared range {}",
                who,
                r.key,
                v,
                range_text(lo, hi)
            ),
            vec![Evidence::new(
                &format!("{who}_{}", r.key),
                v,
                limit,
                "value",
            )],
        ));
        break;
    }
    let (Some(c), Some(s)) = (r.client_value, r.server_value) else {
        return;
    };
    if !c.is_finite() || !s.is_finite() {
        return;
    }
    let abs = rule.and_then(|x| x.tolerance).unwrap_or(cfg.tolerance);
    let rel = rule
        .and_then(|x| x.relative_tolerance)
        .unwrap_or(cfg.relative_tolerance);
    let tol = abs.max(rel * s.abs()).max(1e-9);
    let diff = (c - s).abs();
    if diff <= tol {
        return;
    }
    let q = st.mismatches.entry(r.key.clone()).or_default();
    q.push_back(t);
    while q
        .front()
        .is_some_and(|x| t.saturating_sub(*x) > cfg.window_ms)
    {
        q.pop_front();
    }
    let need = cfg.mismatches_to_flag.max(1) as usize;
    if q.len() < need {
        return;
    }
    let count = q.len();
    q.clear();
    out.push(Flag::new(
        "state.mismatch",
        Category::Economy,
        r.player,
        t,
        severity_from_ratio(diff / tol, 10.0),
        format!(
            "client claimed {} = {} but the server holds {} ({} disagreements within {} ms, tolerance {})",
            r.key, c, s, count, cfg.window_ms, tol
        ),
        vec![
            Evidence::new(&format!("client_{}", r.key), c, s, "value"),
            Evidence::new("difference", diff, tol, "value"),
            Evidence::info("disagreements", count as f64, "count"),
        ],
    ));
}

fn range_text(lo: Option<f64>, hi: Option<f64>) -> String {
    match (lo, hi) {
        (Some(l), Some(h)) => format!("{l}..{h}"),
        (Some(l), None) => format!(">= {l}"),
        (None, Some(h)) => format!("<= {h}"),
        (None, None) => "of finite numbers".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rep(t: u64, key: &str, c: Option<f64>, s: Option<f64>) -> StateReport {
        StateReport {
            player: 4,
            server_time_ms: t,
            key: key.into(),
            client_value: c,
            server_value: s,
            min: None,
            max: None,
        }
    }

    fn cfg() -> StateConfig {
        StateConfig {
            rules: vec![StateRule {
                key: "health".into(),
                min: Some(0.0),
                max: Some(100.0),
                tolerance: Some(1.0),
                relative_tolerance: None,
            }],
            ..StateConfig::default()
        }
    }

    #[test]
    fn repeated_mismatch_flags_once_per_burst() {
        let c = cfg();
        let mut st = StateTracker::default();
        let mut out = Vec::new();
        check(
            &c,
            &mut st,
            &rep(0, "health", Some(80.0), Some(80.5)),
            &mut out,
        );
        assert!(out.is_empty(), "within tolerance");
        check(
            &c,
            &mut st,
            &rep(100, "health", Some(100.0), Some(40.0)),
            &mut out,
        );
        check(
            &c,
            &mut st,
            &rep(200, "health", Some(100.0), Some(35.0)),
            &mut out,
        );
        assert!(out.is_empty(), "two disagreements are not enough");
        assert_eq!(st.pending("health"), 2);
        check(
            &c,
            &mut st,
            &rep(300, "health", Some(100.0), Some(30.0)),
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].rule, "state.mismatch");
        assert!(out[0].severity > 0.9);
        assert_eq!(st.pending("health"), 0);
        // Old disagreements leave the window.
        out.clear();
        check(
            &c,
            &mut st,
            &rep(1_000, "health", Some(9.0), Some(1.0)),
            &mut out,
        );
        check(
            &c,
            &mut st,
            &rep(20_000, "health", Some(9.0), Some(1.0)),
            &mut out,
        );
        check(
            &c,
            &mut st,
            &rep(40_000, "health", Some(9.0), Some(1.0)),
            &mut out,
        );
        assert!(out.is_empty());
    }

    #[test]
    fn bounds_and_relative_tolerance() {
        let c = cfg();
        let mut st = StateTracker::default();
        let mut out = Vec::new();
        check(&c, &mut st, &rep(0, "health", Some(250.0), None), &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].rule, "state.bounds");
        assert!(out[0].summary.contains("client value of health is 250"));
        out.clear();
        check(
            &c,
            &mut st,
            &rep(0, "health", Some(f64::NAN), Some(5.0)),
            &mut out,
        );
        assert_eq!(out[0].rule, "state.bounds");
        out.clear();
        // Bounds sent with the report win over configured ones.
        let mut r = rep(0, "ammo", Some(31.0), Some(31.0));
        r.max = Some(30.0);
        check(&c, &mut st, &r, &mut out);
        assert_eq!(out.len(), 1);
        assert!(out[0].summary.contains("server value") || out[0].summary.contains("client value"));
        out.clear();
        // 2 % of 10000 is 200: a 150 difference in gold is tolerated.
        for i in 0..5 {
            check(
                &c,
                &mut st,
                &rep(i, "gold", Some(10_150.0), Some(10_000.0)),
                &mut out,
            );
        }
        assert!(out.is_empty());
        let off = StateConfig {
            enabled: false,
            ..cfg()
        };
        check(&off, &mut st, &rep(0, "health", Some(1e9), None), &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn default_weights_do_not_override_operator_values() {
        let mut t = TrustConfig::default();
        t.rule_llr.insert("state.bounds".into(), 0.1);
        let t = with_default_llr(t);
        assert_eq!(t.rule_llr["state.bounds"], 0.1);
        assert_eq!(t.rule_llr["state.mismatch"], 1.4);
    }

    #[test]
    fn engine_routes_state_events() {
        let mut e = crate::Engine::default();
        let mut rules = Vec::new();
        for i in 0..3u64 {
            let ev: crate::Event = serde_json::from_value(serde_json::json!({
                "type": "state", "player": 9, "server_time_ms": i * 3000, "key": "ammo",
                "client_value": 999.0, "server_value": 12.0
            }))
            .unwrap();
            for v in e.ingest(&ev) {
                rules.extend(v.flags.into_iter().map(|f| f.rule));
            }
        }
        assert_eq!(rules, ["state.mismatch"]);
        let r = e.trust(9, 9000);
        assert_eq!(r.rules[0].0, "state.mismatch");
        assert!(r.rules[0].1.llr > 1.0, "default weight applied");
    }
}
