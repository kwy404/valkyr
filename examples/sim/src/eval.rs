//! Batch evaluation: runs many seeded matches (in parallel, results in a
//! fixed order so output is deterministic), aggregates detection and false
//! positive rates, and builds ROC tables per detector family.

use crate::arena::Arena;
use crate::profile::{Archetype, Cheat, Role};
use crate::rng::mix;
use crate::run::{run_match, PlayerResult};
use crate::sim::{simulate, MatchData, Scenario};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use valkyr_core::model::LogisticModel;
use valkyr_core::stats::PopulationStats;
use valkyr_core::{Config, Engine};

/// Honest players per mixed match.
pub const HONEST_PER_MATCH: usize = 7;
/// Cheaters per mixed match.
pub const CHEATERS_PER_MATCH: usize = 3;

/// Roles of mixed match number `m`: 7 honest players cycling through the
/// archetypes and 3 cheaters cycling through the cheat list. Players are
/// interleaved so both teams get honest players and cheaters.
pub fn mixed_roles(m: usize) -> Vec<Role> {
    let mut honest: Vec<Role> = (0..HONEST_PER_MATCH)
        .map(|k| {
            Role::Honest(Archetype::CYCLE[(m * HONEST_PER_MATCH + k) % Archetype::CYCLE.len()])
        })
        .collect();
    let cheats: Vec<Role> = (0..CHEATERS_PER_MATCH)
        .map(|k| {
            let c = Cheat::MATCH[(m * CHEATERS_PER_MATCH + k) % Cheat::MATCH.len()];
            // Cheaters have an average or skilled hand underneath.
            let base = if (m + k) % 2 == 0 {
                Archetype::Average
            } else {
                Archetype::Skilled
            };
            Role::Cheater(c, base)
        })
        .collect();
    let mut roles = Vec::new();
    let mut ci = cheats.into_iter();
    for slot in 0..(HONEST_PER_MATCH + CHEATERS_PER_MATCH) {
        if slot % 3 == 1 {
            if let Some(c) = ci.next() {
                roles.push(c);
                continue;
            }
        }
        if !honest.is_empty() {
            roles.push(honest.remove(0));
        } else if let Some(c) = ci.next() {
            roles.push(c);
        }
    }
    roles
}

/// Roles of an honest only match.
pub fn honest_roles(m: usize) -> Vec<Role> {
    (0..10)
        .map(|k| Role::Honest(Archetype::CYCLE[(m * 10 + k) % Archetype::CYCLE.len()]))
        .collect()
}

/// Engine settings shared by a batch.
#[derive(Clone)]
pub struct EngineSetup {
    /// Configuration.
    pub config: Config,
    /// Aim model.
    pub model: LogisticModel,
    /// Population baselines to start from.
    pub population: Option<PopulationStats>,
}

impl EngineSetup {
    /// Default configuration with the given model.
    pub fn new(model: LogisticModel) -> Self {
        EngineSetup {
            config: Config::default(),
            model,
            population: None,
        }
    }

    /// A fresh engine.
    pub fn engine(&self, arena: &Arena) -> Engine {
        let mut e = Engine::new(self.config.clone());
        e.set_world(arena.world.clone());
        e.set_aim_model(self.model.clone());
        if let Some(p) = self.population.as_ref() {
            e.set_population(p.clone());
        }
        e
    }
}

/// Outcome of one match.
#[derive(Clone, Debug)]
pub struct MatchOutcome {
    /// Scenario seed.
    pub seed: u64,
    /// Server time of the match start.
    pub start_ms: u64,
    /// Per player results.
    pub players: Vec<PlayerResult>,
}

/// Number of worker threads.
pub fn default_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2)
        .clamp(1, 8)
}

/// Runs independent matches on several threads. Results come back in the
/// order of `scenarios`.
pub fn run_batch(
    arena: &Arena,
    setup: &EngineSetup,
    scenarios: &[Scenario],
    threads: usize,
) -> Vec<MatchOutcome> {
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<MatchOutcome>>> = Mutex::new(vec![None; scenarios.len()]);
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k >= scenarios.len() {
                    break;
                }
                let sc = &scenarios[k];
                let data = simulate(arena, sc);
                let mut engine = setup.engine(arena);
                let players = run_match(&mut engine, &data, None);
                let o = MatchOutcome {
                    seed: sc.seed,
                    start_ms: sc.time_base_ms,
                    players,
                };
                out.lock().expect("lock")[k] = Some(o);
            });
        }
    });
    out.into_inner()
        .expect("lock")
        .into_iter()
        .map(|o| o.expect("match ran"))
        .collect()
}

/// Simulates a match without judging it.
pub fn simulate_only(arena: &Arena, sc: &Scenario) -> MatchData {
    simulate(arena, sc)
}

/// Fills population baselines from honest only matches, played in order on
/// one engine so every match end feeds the baselines.
pub fn warm_population(
    arena: &Arena,
    setup: &EngineSetup,
    seed: u64,
    matches: usize,
    duration_s: f64,
) -> PopulationStats {
    let mut pop = setup
        .population
        .clone()
        .unwrap_or_else(|| PopulationStats::new(setup.config.population.min_samples));
    let scen: Vec<Scenario> = (0..matches)
        .map(|m| Scenario::new(mix(seed, 0xB00 + m as u64), honest_roles(m), duration_s))
        .collect();
    // Simulation is the expensive part and is independent; judging is cheap.
    let datas = simulate_many(arena, &scen, default_threads());
    for data in &datas {
        let mut e = setup.engine(arena);
        e.set_population(pop.clone());
        run_match(&mut e, data, None);
        pop = e.population().clone();
    }
    pop
}

/// Simulates many scenarios in parallel, results in input order.
pub fn simulate_many(arena: &Arena, scenarios: &[Scenario], threads: usize) -> Vec<MatchData> {
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<MatchData>>> = Mutex::new(vec![None; scenarios.len()]);
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k >= scenarios.len() {
                    break;
                }
                let d = simulate(arena, &scenarios[k]);
                out.lock().expect("lock")[k] = Some(d);
            });
        }
    });
    out.into_inner()
        .expect("lock")
        .into_iter()
        .map(|o| o.expect("simulated"))
        .collect()
}

/// Aggregated rates for one group of player matches.
#[derive(Clone, Debug, Default)]
pub struct Rates {
    /// Player matches.
    pub n: usize,
    /// Reached Review or more.
    pub reviewed: usize,
    /// Got any flag.
    pub flagged: usize,
    /// Seconds from cheat start to Review, for the reviewed ones.
    pub ttd: Vec<f64>,
    /// Flags per rule.
    pub rules: BTreeMap<String, usize>,
    /// Rules that were present when Review was reached (per player match).
    pub review_rules: BTreeMap<String, usize>,
    /// Player matches where `aim.seq` fired.
    pub seq_fired: usize,
    /// Player matches with at least the sequence model's window minimum.
    pub seq_scored: usize,
    /// Sum over player matches of the end of match log odds contributed
    /// per evidence group (ungrouped rules under their own id).
    pub log_odds_by_source: BTreeMap<String, f64>,
}

impl Rates {
    /// Adds one player match.
    pub fn add(&mut self, r: &PlayerResult, start_ms: u64) {
        self.n += 1;
        if r.flagged() {
            self.flagged += 1;
        }
        if r.reviewed() {
            self.reviewed += 1;
            if let Some(t) = r.ttd_s(start_ms) {
                self.ttd.push(t);
            }
            for k in r.rules.keys() {
                *self.review_rules.entry(k.clone()).or_insert(0) += 1;
            }
        }
        for (k, v) in &r.rules {
            *self.rules.entry(k.clone()).or_insert(0) += *v as usize;
        }
        if r.rules.contains_key("aim.seq") {
            self.seq_fired += 1;
        }
        if let Some(rep) = r.report.as_ref() {
            if rep.seq.aggregate.is_some() {
                self.seq_scored += 1;
            }
            let ex = &rep.trust.explain;
            for g in &ex.groups {
                *self
                    .log_odds_by_source
                    .entry(g.group.clone())
                    .or_insert(0.0) += g.applied_llr;
            }
            for c in ex.contributions.iter().filter(|c| c.group.is_none()) {
                *self.log_odds_by_source.entry(c.rule.clone()).or_insert(0.0) += c.applied_llr;
            }
        }
    }
    /// Mean end of match log odds per evidence source.
    pub fn mean_log_odds_by_source(&self) -> BTreeMap<String, f64> {
        self.log_odds_by_source
            .iter()
            .map(|(k, v)| (k.clone(), *v / self.n.max(1) as f64))
            .collect()
    }
    /// Share reviewed.
    pub fn review_rate(&self) -> f64 {
        self.reviewed as f64 / self.n.max(1) as f64
    }
    /// Share flagged.
    pub fn flag_rate(&self) -> f64 {
        self.flagged as f64 / self.n.max(1) as f64
    }
    /// Median time to detection.
    pub fn median_ttd(&self) -> Option<f64> {
        median(&self.ttd)
    }
}

/// Median of a slice.
pub fn median(v: &[f64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    Some(if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    })
}

/// Rates per cheat and per honest archetype.
#[derive(Clone, Debug, Default)]
pub struct Table {
    /// By cheat.
    pub cheats: BTreeMap<Cheat, Rates>,
    /// By honest archetype.
    pub honest: BTreeMap<Archetype, Rates>,
}

impl Table {
    /// Adds every player of a match.
    pub fn add(&mut self, o: &MatchOutcome) {
        for r in &o.players {
            match r.role {
                Role::Honest(a) => self.honest.entry(a).or_default().add(r, o.start_ms),
                Role::Cheater(c, _) => self.cheats.entry(c).or_default().add(r, o.start_ms),
            }
        }
    }
    /// All honest player matches together.
    pub fn honest_total(&self) -> Rates {
        let mut t = Rates::default();
        for r in self.honest.values() {
            t.n += r.n;
            t.reviewed += r.reviewed;
            t.flagged += r.flagged;
            for (k, v) in &r.rules {
                *t.rules.entry(k.clone()).or_insert(0) += v;
            }
            for (k, v) in &r.review_rules {
                *t.review_rules.entry(k.clone()).or_insert(0) += v;
            }
            t.seq_fired += r.seq_fired;
            t.seq_scored += r.seq_scored;
            for (k, v) in &r.log_odds_by_source {
                *t.log_odds_by_source.entry(k.clone()).or_insert(0.0) += v;
            }
        }
        t
    }

    /// Plain text rendering.
    pub fn text(&self) -> String {
        let mut s = String::new();
        s.push_str(&format!(
            "{:<18} {:>6} {:>10} {:>9} {:>9}\n",
            "cheat", "n", "review %", "flag %", "ttd s"
        ));
        for (c, r) in &self.cheats {
            s.push_str(&format!(
                "{:<18} {:>6} {:>10.1} {:>9.1} {:>9}\n",
                c.name(),
                r.n,
                100.0 * r.review_rate(),
                100.0 * r.flag_rate(),
                r.median_ttd().map_or("-".into(), |x| format!("{:.1}", x))
            ));
        }
        s.push_str(&format!(
            "\n{:<18} {:>6} {:>12} {:>12}\n",
            "honest", "n", "FP/1000", "flag/1000"
        ));
        let tot = self.honest_total();
        for (a, r) in self
            .honest
            .iter()
            .map(|(a, r)| (a.name(), r))
            .chain([("all", &tot)])
        {
            s.push_str(&format!(
                "{:<18} {:>6} {:>12.1} {:>12.1}\n",
                a,
                r.n,
                1000.0 * r.review_rate(),
                1000.0 * r.flag_rate()
            ));
        }
        s
    }
}
