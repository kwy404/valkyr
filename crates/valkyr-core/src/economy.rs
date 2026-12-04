//! Economy and state invariants: balances that go negative or past a cap,
//! gains faster than the game allows, balances that do not add up, and
//! unique items that exist twice (duplication exploits).

use crate::event::{EconomyChange, ItemAction, ItemEvent, PlayerId};
use crate::flag::{severity_from_ratio, Category, Evidence, Flag};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Rules for one resource.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResourceRule {
    /// Resource name used in `EconomyChange::resource`.
    pub name: String,
    /// Lowest legal balance.
    #[serde(default)]
    pub min: f64,
    /// Highest legal balance.
    #[serde(default)]
    pub max: Option<f64>,
    /// Largest legal gain in one event.
    #[serde(default)]
    pub max_gain_per_event: Option<f64>,
    /// Largest legal total gain in any 60 second window.
    #[serde(default)]
    pub max_gain_per_minute: Option<f64>,
}

/// Economy configuration.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EconomyConfig {
    /// Declared resources. Undeclared resources only get the balance check.
    pub resources: Vec<ResourceRule>,
    /// Check that each balance equals the previous balance plus the delta.
    pub check_balance_chain: bool,
}

/// Per player economy state.
#[derive(Clone, Debug, Default)]
pub struct EconomyState {
    balances: BTreeMap<String, f64>,
    gains: BTreeMap<String, VecDeque<(u64, f64)>>,
}

/// Checks one resource change.
pub fn check_change(
    cfg: &EconomyConfig,
    st: &mut EconomyState,
    e: &EconomyChange,
    out: &mut Vec<Flag>,
) {
    let rule = cfg.resources.iter().find(|r| r.name == e.resource);
    let p = e.player;
    let t = e.server_time_ms;
    let mk = |rule_id: &str, sev: f64, summary: String, ev: Vec<Evidence>| {
        Flag::new(rule_id, Category::Economy, p, t, sev, summary, ev)
    };
    if cfg.check_balance_chain {
        if let Some(prev) = st.balances.get(&e.resource) {
            let expect = prev + e.delta;
            if (expect - e.balance).abs() > 1e-6 * expect.abs().max(1.0) {
                out.push(mk(
                    "economy.desync",
                    0.8,
                    format!(
                        "{} balance is {} but the previous balance {} plus the change {} gives {} ({})",
                        e.resource, e.balance, prev, e.delta, expect, e.reason
                    ),
                    vec![Evidence::new("balance", e.balance, expect, &e.resource)],
                ));
            }
        }
    }
    st.balances.insert(e.resource.clone(), e.balance);
    let Some(rule) = rule else { return };
    if e.balance < rule.min {
        out.push(mk(
            "economy.negative",
            0.8,
            format!(
                "{} balance fell to {}, below the minimum {}",
                e.resource, e.balance, rule.min
            ),
            vec![Evidence::new("balance", e.balance, rule.min, &e.resource)],
        ));
    }
    if let Some(max) = rule.max {
        if e.balance > max {
            out.push(mk(
                "economy.ceiling",
                0.8,
                format!(
                    "{} balance reached {}, above the cap {}",
                    e.resource, e.balance, max
                ),
                vec![Evidence::new("balance", e.balance, max, &e.resource)],
            ));
        }
    }
    if e.delta > 0.0 {
        if let Some(lim) = rule.max_gain_per_event {
            if e.delta > lim {
                out.push(mk(
                    "economy.gain",
                    severity_from_ratio(e.delta / lim, 10.0),
                    format!(
                        "gained {} {} in one event ({}), limit {}",
                        e.delta, e.resource, e.reason, lim
                    ),
                    vec![Evidence::new("gain", e.delta, lim, &e.resource)],
                ));
            }
        }
        if let Some(lim) = rule.max_gain_per_minute {
            let q = st.gains.entry(e.resource.clone()).or_default();
            q.push_back((t, e.delta));
            while q
                .front()
                .is_some_and(|(x, _)| t.saturating_sub(*x) > 60_000)
            {
                q.pop_front();
            }
            let total: f64 = q.iter().map(|x| x.1).sum();
            if total > lim {
                out.push(mk(
                    "economy.rate",
                    severity_from_ratio(total / lim, 5.0),
                    format!("gained {} {} within 60 s, limit {}", total, e.resource, lim),
                    vec![Evidence::new("gain_per_minute", total, lim, &e.resource)],
                ));
                q.clear();
            }
        }
    }
}

/// Owner registry for unique items.
#[derive(Clone, Debug, Default)]
pub struct ItemLedger {
    owners: BTreeMap<u64, Option<PlayerId>>,
}

/// Checks one item event. Flags go to the player who received the item.
pub fn check_item(ledger: &mut ItemLedger, e: &ItemEvent, out: &mut Vec<Flag>) {
    let t = e.server_time_ms;
    let blame = e.to.or(e.from).unwrap_or(0);
    let mk = |sev: f64, summary: String| {
        Flag::new(
            "economy.dupe",
            Category::Economy,
            blame,
            t,
            sev,
            summary,
            vec![Evidence::info("item", e.item as f64, "id")],
        )
    };
    match e.action {
        ItemAction::Create => {
            if let Some(owner) = ledger.owners.get(&e.item) {
                out.push(mk(
                    0.9,
                    format!(
                        "item {} was created again while still owned by {:?}",
                        e.item, owner
                    ),
                ));
            }
            ledger.owners.insert(e.item, e.to);
        }
        ItemAction::Transfer => match ledger.owners.get(&e.item) {
            None => out.push(mk(
                0.7,
                format!("item {} was transferred but never created", e.item),
            )),
            Some(owner) if *owner != e.from => out.push(mk(
                0.9,
                format!(
                    "item {} was transferred from {:?} but is owned by {:?}",
                    e.item, e.from, owner
                ),
            )),
            _ => {
                ledger.owners.insert(e.item, e.to);
            }
        },
        ItemAction::Destroy => {
            if ledger.owners.remove(&e.item).is_none() {
                out.push(mk(
                    0.6,
                    format!("item {} was destroyed but does not exist", e.item),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invariants() {
        let cfg = EconomyConfig {
            resources: vec![ResourceRule {
                name: "gold".into(),
                min: 0.0,
                max: Some(1000.0),
                max_gain_per_event: Some(100.0),
                max_gain_per_minute: Some(300.0),
            }],
            check_balance_chain: true,
        };
        let mut st = EconomyState::default();
        let mut out = vec![];
        let ch = |t, d, b| EconomyChange {
            player: 1,
            server_time_ms: t,
            resource: "gold".into(),
            delta: d,
            balance: b,
            reason: "kill".into(),
        };
        check_change(&cfg, &mut st, &ch(0, 50.0, 50.0), &mut out);
        assert!(out.is_empty());
        check_change(&cfg, &mut st, &ch(1, 500.0, 550.0), &mut out);
        assert!(out.iter().any(|f| f.rule == "economy.gain"));
        check_change(&cfg, &mut st, &ch(2, 10.0, 900.0), &mut out);
        assert!(out.iter().any(|f| f.rule == "economy.desync"));
        check_change(&cfg, &mut st, &ch(3, -2000.0, -1100.0), &mut out);
        assert!(out.iter().any(|f| f.rule == "economy.negative"));
    }

    #[test]
    fn dupes() {
        let mut l = ItemLedger::default();
        let mut out = vec![];
        let ev = |a, from, to| ItemEvent {
            server_time_ms: 0,
            item: 42,
            action: a,
            from,
            to,
        };
        check_item(&mut l, &ev(ItemAction::Create, None, Some(1)), &mut out);
        check_item(
            &mut l,
            &ev(ItemAction::Transfer, Some(1), Some(2)),
            &mut out,
        );
        assert!(out.is_empty());
        check_item(
            &mut l,
            &ev(ItemAction::Transfer, Some(1), Some(3)),
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].player, 3);
    }
}
