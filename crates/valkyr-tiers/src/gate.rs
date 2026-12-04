//! Server side tier gate.
//!
//! The game server (or `valkyr-server`) calls [`TierGate::evaluate`] for
//! each tier statement that arrives next to a heartbeat it already
//! verified. The gate answers two questions:
//!
//! 1. Admission: does this player meet the operator's tier policy for the
//!    game? A refusal is not a cheating verdict; it is the same kind of
//!    answer as "wrong game version".
//! 2. Evidence: what did the kernel sensor see since the last statement?
//!    New counters become `valkyr_core` [`Flag`]s in the `client`
//!    category with low severity. Like every client signal they are hints
//!    for the trust ledger and never decide on their own.

use crate::policy::{KernelMode, PolicyFile, Tier};
use crate::statement::{KernelSummary, SensorState, TierStatement};
use std::collections::HashMap;
use valkyr_core::event::PlayerId;
use valkyr_core::flag::{Category, Evidence, Flag};

/// Answer for one statement.
#[derive(Debug, Clone, PartialEq)]
pub struct GateDecision {
    /// The player may stay in (or join) the match.
    pub admit: bool,
    /// Why the player was refused, in plain words for logs and the client.
    pub reason: Option<String>,
    /// New evidence for the trust ledger.
    pub flags: Vec<Flag>,
}

#[derive(Debug, Clone, Default)]
struct Seen {
    session: String,
    counter: u64,
    sensor: SensorState,
    kernel: KernelSummary,
}

/// Evaluates tier statements against a policy file.
#[derive(Debug, Clone)]
pub struct TierGate {
    policy: PolicyFile,
    seen: HashMap<PlayerId, Seen>,
}

/// Severity of each kernel rule. Low on purpose: the server side tier
/// decides, these only move the trust estimate a little.
pub const RULES: &[(&str, f64)] = &[
    ("client.kernel.memory_access_blocked", 0.3),
    ("client.kernel.remote_thread", 0.5),
    ("client.kernel.vulnerable_driver", 0.4),
    ("client.kernel.unsigned_driver", 0.3),
    ("client.kernel.event_flood", 0.2),
    ("client.kernel.sensor_lost", 0.5),
];

fn severity(rule: &str) -> f64 {
    RULES
        .iter()
        .find(|(r, _)| *r == rule)
        .map_or(0.2, |(_, s)| *s)
}

impl TierGate {
    /// Creates a gate.
    pub fn new(policy: PolicyFile) -> Self {
        TierGate {
            policy,
            seen: HashMap::new(),
        }
    }

    /// Forgets a player (end of match or disconnect).
    pub fn forget(&mut self, player: PlayerId) {
        self.seen.remove(&player);
    }

    /// Checks a statement. `verified_session` and `verified_counter` come
    /// from the heartbeat the server just verified; a statement naming any
    /// other heartbeat is ignored and treated as missing.
    pub fn evaluate(
        &mut self,
        player: PlayerId,
        now_ms: u64,
        statement: Option<&TierStatement>,
        verified_session: &str,
        verified_counter: u64,
        game_id: &str,
    ) -> GateDecision {
        let Some(game) = self.policy.game(game_id).cloned() else {
            return refuse(format!("game {game_id} has no tier policy on this server"));
        };
        let st = statement.filter(|s| {
            s.game == game_id
                && s.session_id == verified_session
                && s.heartbeat_counter == verified_counter
        });
        let tier = st.map_or(Tier::Server, |s| s.tier);
        let sensor = st.map_or(SensorState::Off, |s| s.sensor);
        if tier < game.minimum_tier {
            return refuse(format!(
                "{} requires protection tier {} or higher, the client runs tier {}",
                game.name, game.minimum_tier as u8, tier as u8
            ));
        }
        let mut flags = Vec::new();
        let prev = self
            .seen
            .get(&player)
            .filter(|p| p.session == verified_session)
            .cloned();
        if let Some(p) = &prev {
            if p.sensor == SensorState::Armed
                && sensor != SensorState::Armed
                && game.kernel != KernelMode::Off
            {
                flags.push(flag(
                    player,
                    now_ms,
                    "client.kernel.sensor_lost",
                    "the kernel sensor stopped during the match".into(),
                    vec![],
                ));
            }
        }
        if game.kernel == KernelMode::Required && sensor != SensorState::Armed {
            self.remember(
                player,
                verified_session,
                verified_counter,
                sensor,
                KernelSummary::default(),
            );
            return GateDecision {
                admit: false,
                reason: Some(format!(
                    "{} requires the optional kernel sensor (tier 3)",
                    game.name
                )),
                flags,
            };
        }
        let kernel = st
            .and_then(|s| s.kernel)
            .filter(|_| sensor == SensorState::Armed);
        if let Some(k) = kernel {
            let base = prev.map(|p| p.kernel).unwrap_or_default();
            if k.last_seq < base.last_seq {
                flags.push(flag(
                    player,
                    now_ms,
                    "client.kernel.sensor_lost",
                    "the sensor batch sequence went backwards".into(),
                    vec![],
                ));
            }
            let d = k.since(&base);
            let blocked = d.handles_stripped + d.access_blocked + d.access_observed;
            let mut push = |rule: &str, n: u32, what: &str| {
                if n > 0 {
                    flags.push(flag(
                        player,
                        now_ms,
                        rule,
                        format!("{n} {what}"),
                        vec![Evidence::info("count", f64::from(n), "events")],
                    ));
                }
            };
            push(
                "client.kernel.memory_access_blocked",
                blocked,
                "attempts to read or write game memory from another process",
            );
            push(
                "client.kernel.remote_thread",
                d.remote_threads,
                "threads started inside the game by another process",
            );
            push(
                "client.kernel.vulnerable_driver",
                d.known_bad_drivers,
                "known vulnerable drivers loaded",
            );
            push(
                "client.kernel.unsigned_driver",
                d.unsigned_drivers,
                "unsigned drivers loaded",
            );
            push(
                "client.kernel.event_flood",
                d.dropped,
                "sensor events dropped because of a flood",
            );
            self.remember(player, verified_session, verified_counter, sensor, k);
        } else {
            self.remember(
                player,
                verified_session,
                verified_counter,
                sensor,
                KernelSummary::default(),
            );
        }
        GateDecision {
            admit: true,
            reason: None,
            flags,
        }
    }

    fn remember(
        &mut self,
        player: PlayerId,
        session: &str,
        counter: u64,
        sensor: SensorState,
        kernel: KernelSummary,
    ) {
        self.seen.insert(
            player,
            Seen {
                session: session.into(),
                counter,
                sensor,
                kernel,
            },
        );
    }

    /// Last heartbeat counter seen for a player, for diagnostics.
    pub fn last_counter(&self, player: PlayerId) -> Option<u64> {
        self.seen.get(&player).map(|s| s.counter)
    }
}

fn refuse(reason: String) -> GateDecision {
    GateDecision {
        admit: false,
        reason: Some(reason),
        flags: Vec::new(),
    }
}

fn flag(
    player: PlayerId,
    now_ms: u64,
    rule: &str,
    summary: String,
    evidence: Vec<Evidence>,
) -> Flag {
    Flag::new(
        rule,
        Category::Client,
        player,
        now_ms,
        severity(rule),
        summary,
        evidence,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::GamePolicy;

    fn gate(kernel: KernelMode) -> TierGate {
        TierGate::new(PolicyFile {
            games: vec![GamePolicy {
                kernel,
                ..GamePolicy::new("arena", "Arena")
            }],
        })
    }

    fn st(
        counter: u64,
        tier: Tier,
        sensor: SensorState,
        kernel: Option<KernelSummary>,
    ) -> TierStatement {
        TierStatement {
            game: "arena".into(),
            session_id: "s1".into(),
            heartbeat_counter: counter,
            tier,
            sensor,
            kernel,
        }
    }

    #[test]
    fn unknown_game_and_low_tier_are_refused() {
        let mut g = gate(KernelMode::Off);
        assert!(!g.evaluate(1, 0, None, "s1", 1, "other").admit);
        let d = g.evaluate(1, 0, None, "s1", 1, "arena");
        assert!(!d.admit);
        assert!(d.reason.unwrap().contains("tier 2"));
        assert!(
            g.evaluate(
                1,
                0,
                Some(&st(1, Tier::ClientUser, SensorState::Off, None)),
                "s1",
                1,
                "arena"
            )
            .admit
        );
    }

    #[test]
    fn statement_for_another_heartbeat_is_ignored() {
        let mut g = gate(KernelMode::Off);
        let d = g.evaluate(
            1,
            0,
            Some(&st(7, Tier::ClientUser, SensorState::Off, None)),
            "s1",
            8,
            "arena",
        );
        assert!(!d.admit);
    }

    #[test]
    fn required_kernel_refuses_without_sensor() {
        let mut g = gate(KernelMode::Required);
        let d = g.evaluate(
            1,
            0,
            Some(&st(1, Tier::ClientUser, SensorState::Off, None)),
            "s1",
            1,
            "arena",
        );
        assert!(!d.admit);
        assert!(d.flags.is_empty(), "a refusal is not evidence");
        let ok = g.evaluate(
            1,
            0,
            Some(&st(
                2,
                Tier::Kernel,
                SensorState::Armed,
                Some(KernelSummary::default()),
            )),
            "s1",
            2,
            "arena",
        );
        assert!(ok.admit);
    }

    #[test]
    fn kernel_counters_become_flags_once() {
        let mut g = gate(KernelMode::Optional);
        let k1 = KernelSummary {
            handles_stripped: 2,
            batches: 1,
            last_seq: 1,
            ..Default::default()
        };
        let d = g.evaluate(
            9,
            5,
            Some(&st(1, Tier::Kernel, SensorState::Armed, Some(k1))),
            "s1",
            1,
            "arena",
        );
        assert!(d.admit);
        assert_eq!(d.flags.len(), 1);
        assert_eq!(d.flags[0].rule, "client.kernel.memory_access_blocked");
        assert_eq!(d.flags[0].category, Category::Client);
        assert!(d.flags[0].severity <= 0.5);
        let same = g.evaluate(
            9,
            6,
            Some(&st(2, Tier::Kernel, SensorState::Armed, Some(k1))),
            "s1",
            2,
            "arena",
        );
        assert!(same.flags.is_empty());
        let k2 = KernelSummary {
            remote_threads: 1,
            known_bad_drivers: 1,
            last_seq: 2,
            ..k1
        };
        let more = g.evaluate(
            9,
            7,
            Some(&st(3, Tier::Kernel, SensorState::Armed, Some(k2))),
            "s1",
            3,
            "arena",
        );
        let rules: Vec<&str> = more.flags.iter().map(|f| f.rule.as_str()).collect();
        assert_eq!(
            rules,
            [
                "client.kernel.remote_thread",
                "client.kernel.vulnerable_driver"
            ]
        );
        let lost = g.evaluate(
            9,
            8,
            Some(&st(4, Tier::ClientUser, SensorState::Unavailable, None)),
            "s1",
            4,
            "arena",
        );
        assert!(
            lost.admit,
            "optional kernel: losing the sensor is evidence, not a refusal"
        );
        assert_eq!(lost.flags[0].rule, "client.kernel.sensor_lost");
        g.forget(9);
        assert_eq!(g.last_counter(9), None);
    }

    #[test]
    fn every_rule_has_a_severity_below_one() {
        for (_, s) in RULES {
            assert!(*s > 0.0 && *s <= 0.5);
        }
    }
}
