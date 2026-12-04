//! The evaluation, training and demo commands, and the files they write.

use crate::arena::Arena;
use crate::eval::{
    default_threads, honest_roles, median, mixed_roles, run_batch, warm_population, EngineSetup,
    MatchOutcome, Rates, Table,
};
use crate::profile::{Archetype, Cheat, Role};
use crate::rng::mix;
use crate::run::{run_match, PlayerResult};
use crate::sim::{simulate, Scenario, TICK_HZ};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use valkyr_core::model::{auc, roc, LogisticModel, StumpModel, TrainOptions};
use valkyr_core::stats::PopulationStats;
use valkyr_core::{Action, Engine};

/// Aim features the model is trained on, as named in match reports.
pub const AIM_FEATURES: [&str; 14] = [
    "snap_rate",
    "overshoot_ratio",
    "time_to_target_ms",
    "reaction_ms",
    "trigger_delay_ms",
    "submovements",
    "vel_cv",
    "switch_ms",
    "fitts_slope",
    "fitts_r2",
    "headshot_ratio",
    "accuracy",
    "flick_ratio",
    "offgrid_ratio",
];

/// Probability at which the engine's aim model flags (the core default).
pub const ENGINE_THRESHOLD: f64 = 0.97;

/// Root of the repository (two levels above this crate).
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// Path of the bundled aim model.
pub fn model_path() -> PathBuf {
    repo_root()
        .join("crates")
        .join("valkyr-core")
        .join("models")
        .join("aim.json")
}

/// The aim model on disk if it parses, else the one compiled into the core.
pub fn load_model() -> LogisticModel {
    std::fs::read_to_string(model_path())
        .ok()
        .and_then(|s| LogisticModel::from_json(&s).ok())
        .unwrap_or_else(valkyr_core::aim::default_model)
}

/// Mixed match scenarios with seeds derived from `seed` and `salt`.
pub fn mixed_scenarios(seed: u64, salt: u64, n: usize, duration_s: f64) -> Vec<Scenario> {
    (0..n)
        .map(|m| Scenario::new(mix(seed, salt + m as u64), mixed_roles(m), duration_s))
        .collect()
}

fn honest_scenarios(seed: u64, salt: u64, n: usize, duration_s: f64) -> Vec<Scenario> {
    (0..n)
        .map(|m| Scenario::new(mix(seed, salt + m as u64), honest_roles(m), duration_s))
        .collect()
}

/// Aim feature vector of a match report; missing features are NaN.
pub fn aim_vector(r: &PlayerResult) -> Option<Vec<f64>> {
    let rep = r.report.as_ref()?;
    Some(
        AIM_FEATURES
            .iter()
            .map(|k| rep.features.get(*k).copied().unwrap_or(f64::NAN))
            .collect(),
    )
}

/// Labeled aim samples: honest players (false) and aim cheaters (true).
/// Other cheaters are left out, they aim like humans.
pub fn aim_samples(outs: &[MatchOutcome]) -> (Vec<Vec<f64>>, Vec<bool>) {
    let mut x = Vec::new();
    let mut y = Vec::new();
    for o in outs {
        for r in &o.players {
            let label = match r.role {
                Role::Honest(_) => false,
                Role::Cheater(c, _) if c.is_aim() => true,
                Role::Cheater(..) => continue,
            };
            if let Some(v) = aim_vector(r) {
                x.push(v);
                y.push(label);
            }
        }
    }
    (x, y)
}

/// Outcome of `train`.
#[derive(Clone, Debug)]
pub struct TrainResult {
    /// The calibrated logistic model.
    pub model: LogisticModel,
    /// Test AUC of the logistic model.
    pub logistic_auc: f64,
    /// Test AUC of the boosted stumps.
    pub stump_auc: f64,
    /// Train AUC of the logistic model.
    pub train_auc: f64,
    /// Logistic importances.
    pub importances: Vec<(String, f64)>,
    /// Stump importances.
    pub stump_importances: Vec<(String, f64)>,
    /// Samples (positives, negatives) in train and test.
    pub counts: [(usize, usize); 2],
    /// Logit shift applied to the bias.
    pub bias_shift: f64,
    /// Test honest players at or above the engine threshold.
    pub test_honest_over: usize,
    /// Test aim cheaters at or above the engine threshold.
    pub test_cheat_over: usize,
    /// Seeds description.
    pub seeds: String,
}

fn logit(p: f64) -> f64 {
    (p / (1.0 - p)).ln()
}

/// Trains the aim model on `train` matches and tests it on `test`
/// matches with disjoint seeds.
pub fn train(arena: &Arena, seed: u64, train: usize, test: usize, duration_s: f64) -> TrainResult {
    let setup = EngineSetup::new(valkyr_core::aim::default_model());
    let threads = default_threads();
    let tr = run_batch(
        arena,
        &setup,
        &mixed_scenarios(seed, 0x7000_0000, train, duration_s),
        threads,
    );
    let te = run_batch(
        arena,
        &setup,
        &mixed_scenarios(seed, 0x8000_0000, test, duration_s),
        threads,
    );
    let (xtr, ytr) = aim_samples(&tr);
    let (xte, yte) = aim_samples(&te);
    let names: Vec<String> = AIM_FEATURES.iter().map(|s| s.to_string()).collect();
    let opts = TrainOptions {
        epochs: 1500,
        learning_rate: 0.3,
        l2: 0.01,
        balance_classes: true,
    };
    let mut model = LogisticModel::train("aim", names.clone(), &xtr, &ytr, &opts);
    model.version = 1;
    // Calibration: the engine flags at a fixed probability, and it judges
    // running features several times per match, which are noisier than
    // the end of match features used here. Shift the bias so the most
    // aim-like honest training player sits two logits below the threshold.
    let honest_max = xtr
        .iter()
        .zip(&ytr)
        .filter(|(_, y)| !**y)
        .map(|(x, _)| model.predict(x).logit)
        .fold(f64::NEG_INFINITY, f64::max);
    let shift = (honest_max + 2.0 - logit(ENGINE_THRESHOLD)).max(0.0);
    model.bias -= shift;
    let score = |m: &LogisticModel, x: &[Vec<f64>]| -> Vec<f64> {
        x.iter().map(|v| m.predict(v).probability).collect()
    };
    let pte = score(&model, &xte);
    let stumps = StumpModel::train("aim_stumps", names, &xtr, &ytr, 60, 0.3);
    let ste: Vec<f64> = xte.iter().map(|v| stumps.predict(v).probability).collect();
    let pos = |y: &[bool]| y.iter().filter(|b| **b).count();
    TrainResult {
        logistic_auc: auc(&pte, &yte),
        stump_auc: auc(&ste, &yte),
        train_auc: auc(&score(&model, &xtr), &ytr),
        importances: model.feature_importance(),
        stump_importances: stumps.feature_importance(),
        counts: [
            (pos(&ytr), ytr.len() - pos(&ytr)),
            (pos(&yte), yte.len() - pos(&yte)),
        ],
        bias_shift: shift,
        test_honest_over: pte
            .iter()
            .zip(&yte)
            .filter(|(p, y)| !**y && **p >= ENGINE_THRESHOLD)
            .count(),
        test_cheat_over: pte
            .iter()
            .zip(&yte)
            .filter(|(p, y)| **y && **p >= ENGINE_THRESHOLD)
            .count(),
        seeds: format!(
            "train mix({seed}, 0x70000000 + m) for m < {train}, test mix({seed}, 0x80000000 + m) for m < {test}"
        ),
        model,
    }
}

/// Plain text summary of a training run.
pub fn train_text(t: &TrainResult) -> String {
    let mut s = format!(
        "aim model: train {} cheaters / {} honest, test {} / {}\n\
         logistic AUC test {:.3} (train {:.3}), boosted stumps AUC test {:.3}\n\
         bias shift {:.2}; test players over p {:.2}: {} aim cheaters, {} honest\n\
         importances (|weight| on standardized inputs):\n",
        t.counts[0].0,
        t.counts[0].1,
        t.counts[1].0,
        t.counts[1].1,
        t.logistic_auc,
        t.train_auc,
        t.stump_auc,
        t.bias_shift,
        ENGINE_THRESHOLD,
        t.test_cheat_over,
        t.test_honest_over
    );
    let w: BTreeMap<&str, f64> = t
        .model
        .features
        .iter()
        .map(String::as_str)
        .zip(t.model.weights.iter().copied())
        .collect();
    for (k, v) in &t.importances {
        s.push_str(&format!(
            "  {:<18} {:>6.3}  weight {:+.3}\n",
            k,
            v,
            w.get(k.as_str()).copied().unwrap_or(0.0)
        ));
    }
    s
}

/// Writes the model as pretty JSON to the bundled model path.
pub fn write_model(model: &LogisticModel) -> std::io::Result<PathBuf> {
    let p = model_path();
    let mut s = model.to_json().map_err(std::io::Error::other)?;
    s.push('\n');
    std::fs::write(&p, s)?;
    Ok(p)
}

/// Sizes of an evaluation run.
#[derive(Clone, Copy, Debug)]
pub struct Sizes {
    /// Honest matches used to warm the population baselines.
    pub warm: usize,
    /// Mixed matches.
    pub mixed: usize,
    /// Honest only matches.
    pub honest: usize,
    /// Smurf series.
    pub smurf_series: usize,
    /// Matches per smurf series.
    pub smurf_len: usize,
    /// Match length in seconds.
    pub duration_s: f64,
}

impl Sizes {
    /// The full evaluation.
    pub fn full() -> Self {
        Sizes {
            warm: 40,
            mixed: 300,
            honest: 100,
            smurf_series: 12,
            smurf_len: 8,
            duration_s: 120.0,
        }
    }
    /// A small run.
    pub fn small(matches: usize) -> Self {
        Sizes {
            warm: 0,
            mixed: matches,
            honest: 0,
            smurf_series: 0,
            smurf_len: 0,
            duration_s: 60.0,
        }
    }
}

/// One smurf series row.
#[derive(Clone, Debug, Default)]
pub struct SmurfRow {
    /// Player series.
    pub n: usize,
    /// Series with at least one `account.smurf` flag.
    pub flagged: usize,
    /// Matches into the series at the first flag.
    pub first_match: Vec<f64>,
}

/// ROC of one score for one detector family.
#[derive(Clone, Debug)]
pub struct FamilyRoc {
    /// Family.
    pub family: &'static str,
    /// What the score is.
    pub score: String,
    /// Area under the curve.
    pub auc: f64,
    /// Positives (cheaters of the family).
    pub positives: usize,
    /// Negatives (honest players).
    pub negatives: usize,
    /// Downsampled `[fpr, tpr, threshold]`.
    pub points: Vec<[f64; 3]>,
}

/// Everything an evaluation produced.
#[derive(Clone, Debug)]
pub struct EvalOutput {
    /// Mixed matches.
    pub mixed: Table,
    /// Honest only matches.
    pub honest_only: Table,
    /// Smurf series: (`smurf`, honest `new_account`).
    pub smurf: [SmurfRow; 2],
    /// ROC tables.
    pub rocs: Vec<FamilyRoc>,
    /// Warmed population.
    pub population: Option<PopulationStats>,
    /// `stats.outlier` flags on (honest, cheater) players in mixed matches.
    pub outlier_flags: (usize, usize),
    /// Players with any `stats.outlier` flag (honest, cheater).
    pub outlier_players: (usize, usize),
}

fn round(x: f64, d: i32) -> f64 {
    let k = 10f64.powi(d);
    (x * k).round() / k
}

fn family_rule_score(r: &PlayerResult, prefixes: &[&str]) -> f64 {
    r.llr(prefixes)
}

/// Score of one player match.
type Score = fn(&PlayerResult) -> f64;
/// Family name, membership test and the scores to plot.
type Family = (&'static str, fn(Cheat) -> bool, Vec<(&'static str, Score)>);

fn family_rocs(outs: &[&MatchOutcome]) -> Vec<FamilyRoc> {
    let families: [Family; 4] = [
        (
            "aim",
            Cheat::is_aim,
            vec![
                (
                    "aim model probability (end of match)",
                    |r: &PlayerResult| r.report.as_ref().map_or(0.0, |x| x.aim_probability),
                ),
                ("evidence from aim.* rules (llr)", |r: &PlayerResult| {
                    family_rule_score(r, &["aim."])
                }),
                (
                    "sequence model aggregate (largest over checkpoints)",
                    |r: &PlayerResult| {
                        r.report
                            .as_ref()
                            .and_then(|x| x.seq.max_aggregate)
                            .unwrap_or(-7.0)
                    },
                ),
            ],
        ),
        (
            "info",
            Cheat::is_info,
            vec![
                ("evidence from info.* rules (llr)", |r: &PlayerResult| {
                    family_rule_score(r, &["info."])
                }),
                ("hidden_track_ratio feature", |r: &PlayerResult| {
                    r.report
                        .as_ref()
                        .and_then(|x| x.features.get("hidden_track_ratio").copied())
                        .unwrap_or(0.0)
                }),
                ("preaim_ratio feature", |r: &PlayerResult| {
                    r.report
                        .as_ref()
                        .and_then(|x| x.features.get("preaim_ratio").copied())
                        .unwrap_or(0.0)
                }),
            ],
        ),
        (
            "movement",
            Cheat::is_movement,
            vec![(
                "evidence from movement.* rules (llr)",
                |r: &PlayerResult| family_rule_score(r, &["movement."]),
            )],
        ),
        (
            "network",
            Cheat::is_network,
            vec![("evidence from network.* rules (llr)", |r: &PlayerResult| {
                family_rule_score(r, &["network."])
            })],
        ),
    ];
    let mut res = Vec::new();
    for (family, member, scores) in families {
        for (name, f) in scores {
            let mut s = Vec::new();
            let mut y = Vec::new();
            for o in outs {
                for r in &o.players {
                    let label = match r.role {
                        Role::Honest(_) => false,
                        Role::Cheater(c, _) if member(c) => true,
                        Role::Cheater(..) => continue,
                    };
                    s.push(f(r));
                    y.push(label);
                }
            }
            let pts = roc(&s, &y);
            let step = (pts.len() / 24).max(1);
            let mut points: Vec<[f64; 3]> = pts
                .iter()
                .enumerate()
                .filter(|(k, _)| k % step == 0 || *k + 1 == pts.len())
                .map(|(_, p)| {
                    [
                        round(p.fpr, 4),
                        round(p.tpr, 4),
                        if p.threshold.is_finite() {
                            round(p.threshold, 4)
                        } else {
                            -1.0
                        },
                    ]
                })
                .collect();
            points.dedup_by(|a, b| a[0] == b[0] && a[1] == b[1]);
            let positives = y.iter().filter(|b| **b).count();
            res.push(FamilyRoc {
                family,
                score: name.to_string(),
                auc: auc(&s, &y),
                positives,
                negatives: y.len() - positives,
                points,
            });
        }
    }
    res
}

/// Smurf series: one engine per series with smurf detection on, an
/// experienced player on a fresh account against honest new accounts.
fn smurf_series(arena: &Arena, setup: &EngineSetup, seed: u64, sizes: &Sizes) -> [SmurfRow; 2] {
    let mut rows = [SmurfRow::default(), SmurfRow::default()];
    let mut cfg = setup.config.clone();
    cfg.accounts.smurf = true;
    for s in 0..sizes.smurf_series {
        let sseed = mix(seed, 0x5300_0000 + s as u64);
        let roles: Vec<Role> = (0..10)
            .map(|k| match k {
                0 => Role::Cheater(Cheat::Smurf, Archetype::Pro),
                1..=3 => Role::Honest(Archetype::NewAccount),
                _ => Role::Honest(Archetype::CYCLE[(s + k) % Archetype::CYCLE.len()]),
            })
            .collect();
        let mut engine = Engine::new(cfg.clone());
        engine.set_world(arena.world.clone());
        engine.set_aim_model(setup.model.clone());
        if let Some(p) = setup.population.as_ref() {
            engine.set_population(p.clone());
        }
        let mut first = [None::<usize>; 4];
        let period_ms = ((sizes.duration_s + 30.0) * 1000.0) as u64;
        for m in 0..sizes.smurf_len {
            let mut sc = Scenario::new(mix(sseed, m as u64), roles.clone(), sizes.duration_s);
            sc.skill_seed = Some(sseed);
            sc.time_base_ms = m as u64 * period_ms;
            for (k, slot) in sc.accounts.iter_mut().enumerate().take(4) {
                // The smurf climbs fast, new players drift up slowly.
                let rating = if k == 0 {
                    800.0 + 45.0 * m as f64
                } else {
                    820.0 + 30.0 * k as f64 + 4.0 * m as f64
                };
                *slot = Some((rating, 2 + m as u32));
            }
            let data = simulate(arena, &sc);
            let res = run_match(&mut engine, &data, None);
            for r in res.iter().take(4) {
                let k = (r.id - 1) as usize;
                if first[k].is_none() && r.rules.contains_key("account.smurf") {
                    first[k] = Some(m + 1);
                }
            }
        }
        for (k, f) in first.iter().enumerate() {
            let row = &mut rows[usize::from(k > 0)];
            row.n += 1;
            if let Some(m) = f {
                row.flagged += 1;
                row.first_match.push(*m as f64);
            }
        }
    }
    rows
}

/// Runs the evaluation.
pub fn evaluate(arena: &Arena, model: &LogisticModel, seed: u64, sizes: &Sizes) -> EvalOutput {
    let mut setup = EngineSetup::new(model.clone());
    let threads = default_threads();
    if sizes.warm > 0 {
        setup.population = Some(warm_population(
            arena,
            &setup,
            mix(seed, 0x3000_0000),
            sizes.warm,
            sizes.duration_s,
        ));
    }
    let mixed_out = run_batch(
        arena,
        &setup,
        &mixed_scenarios(seed, 0x1000_0000, sizes.mixed, sizes.duration_s),
        threads,
    );
    let honest_out = run_batch(
        arena,
        &setup,
        &honest_scenarios(seed, 0x2000_0000, sizes.honest, sizes.duration_s),
        threads,
    );
    let mut mixed = Table::default();
    let mut outlier_flags = (0, 0);
    let mut outlier_players = (0, 0);
    for o in &mixed_out {
        mixed.add(o);
        for r in &o.players {
            let n = r.rules.get("stats.outlier").copied().unwrap_or(0) as usize;
            let honest = matches!(r.role, Role::Honest(_));
            if honest {
                outlier_flags.0 += n;
                outlier_players.0 += usize::from(n > 0);
            } else {
                outlier_flags.1 += n;
                outlier_players.1 += usize::from(n > 0);
            }
        }
    }
    let mut honest_only = Table::default();
    for o in &honest_out {
        honest_only.add(o);
    }
    let all: Vec<&MatchOutcome> = mixed_out.iter().chain(&honest_out).collect();
    let rocs = family_rocs(&all);
    let smurf = if sizes.smurf_series > 0 {
        smurf_series(arena, &setup, seed, sizes)
    } else {
        [SmurfRow::default(), SmurfRow::default()]
    };
    EvalOutput {
        mixed,
        honest_only,
        smurf,
        rocs,
        population: setup.population,
        outlier_flags,
        outlier_players,
    }
}

fn honest_rows(t: &Table) -> Vec<Value> {
    let tot = t.honest_total();
    t.honest
        .iter()
        .map(|(a, r)| (a.name(), r))
        .chain([("all", &tot)])
        .map(|(a, r)| {
            json!({
                "archetype": a,
                "player_matches": r.n,
                "fp_per_1000": round(1000.0 * r.review_rate(), 2),
                "any_flag_per_1000": round(1000.0 * r.flag_rate(), 2),
                "rules": r.rules,
                "aim_seq_fired": r.seq_fired,
                "mean_log_odds_by_source": rounded(&r.mean_log_odds_by_source()),
            })
        })
        .collect()
}

fn cheat_row(c: Cheat, r: &Rates) -> Value {
    json!({
        "cheat": c.name(),
        "detection_rate": round(r.review_rate(), 4),
        "any_flag_rate": round(r.flag_rate(), 4),
        "median_ttd_s": r.median_ttd().map(|x| round(x, 1)),
        "matches": r.n,
        "rules": r.rules,
        "aim_seq_fired_rate": round(r.seq_fired as f64 / r.n.max(1) as f64, 4),
        "seq_scored_rate": round(r.seq_scored as f64 / r.n.max(1) as f64, 4),
        "mean_log_odds_by_source": rounded(&r.mean_log_odds_by_source()),
    })
}

fn rounded(m: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    m.iter().map(|(k, v)| (k.clone(), round(*v, 3))).collect()
}

/// Summary of the bundled sequence model for the outputs.
pub fn seq_model_json() -> Value {
    match valkyr_core::seq::default_model() {
        Some(m) => json!({
            "name": m.name,
            "version": m.version,
            "parameters": m.parameters(),
            "threshold_log_odds": m.aggregate.threshold,
            "top_fraction": m.aggregate.top_fraction,
            "min_windows": m.aggregate.min_windows,
            "held_out": m.metadata.get("held_out"),
            "trainer": m.metadata.get("command"),
        }),
        None => Value::Null,
    }
}

/// Combined honest table of mixed and honest only matches.
pub fn honest_combined(e: &EvalOutput) -> Table {
    let mut t = Table::default();
    for src in [&e.mixed, &e.honest_only] {
        for (a, r) in &src.honest {
            let d = t.honest.entry(*a).or_default();
            d.n += r.n;
            d.reviewed += r.reviewed;
            d.flagged += r.flagged;
            for (k, v) in &r.rules {
                *d.rules.entry(k.clone()).or_insert(0) += v;
            }
            for (k, v) in &r.review_rules {
                *d.review_rules.entry(k.clone()).or_insert(0) += v;
            }
            d.seq_fired += r.seq_fired;
            d.seq_scored += r.seq_scored;
            for (k, v) in &r.log_odds_by_source {
                *d.log_odds_by_source.entry(k.clone()).or_insert(0.0) += v;
            }
        }
    }
    t
}

/// Run facts shown in the outputs.
#[derive(Clone, Debug)]
pub struct RunInfo {
    /// Base seed.
    pub seed: u64,
    /// Sizes.
    pub sizes: Sizes,
    /// Machine description.
    pub machine: String,
    /// Command line.
    pub command: String,
    /// Wall clock seconds.
    pub runtime_s: f64,
    /// Training result, when this run trained the model.
    pub train: Option<TrainResult>,
}

/// Machine description from `VALKYR_MACHINE`, else the processor
/// identifier and thread count.
pub fn machine() -> String {
    if let Ok(m) = std::env::var("VALKYR_MACHINE") {
        return m;
    }
    let cpu = std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "unknown cpu".into());
    let threads = std::thread::available_parallelism().map_or(0, |n| n.get());
    format!(
        "{}, {} hardware threads, {}",
        cpu,
        threads,
        std::env::consts::OS
    )
}

/// The eval.json document.
pub fn eval_json(e: &EvalOutput, model: &LogisticModel, info: &RunInfo) -> Value {
    let honest = honest_combined(e);
    let w: BTreeMap<&str, f64> = model
        .features
        .iter()
        .map(String::as_str)
        .zip(model.weights.iter().copied())
        .collect();
    let importances: Vec<Value> = model
        .feature_importance()
        .iter()
        .map(|(k, v)| {
            json!({
                "feature": k,
                "importance": round(*v, 4),
                "weight": round(w.get(k.as_str()).copied().unwrap_or(0.0), 4),
            })
        })
        .collect();
    let train = info.train.as_ref().map(|t| {
        json!({
            "logistic_test_auc": round(t.logistic_auc, 4),
            "logistic_train_auc": round(t.train_auc, 4),
            "stump_test_auc": round(t.stump_auc, 4),
            "train_samples": {"cheaters": t.counts[0].0, "honest": t.counts[0].1},
            "test_samples": {"cheaters": t.counts[1].0, "honest": t.counts[1].1},
            "bias_shift": round(t.bias_shift, 4),
            "test_over_threshold": {"cheaters": t.test_cheat_over, "honest": t.test_honest_over},
            "stump_importances": t.stump_importances.iter().take(8)
                .map(|(k, v)| json!({"feature": k, "importance": round(*v, 4)})).collect::<Vec<_>>(),
            "seeds": t.seeds,
        })
    });
    json!({
        "generator": "valkyr-sim eval",
        "seed": info.seed,
        "machine": info.machine,
        "command": info.command,
        "runtime_s": round(info.runtime_s, 1),
        "tick_hz": TICK_HZ,
        "match_seconds": info.sizes.duration_s,
        "matches": {
            "warmup_honest": info.sizes.warm,
            "mixed": info.sizes.mixed,
            "honest_only": info.sizes.honest,
            "smurf_series": info.sizes.smurf_series,
            "smurf_series_length": info.sizes.smurf_len,
        },
        "detection_level": "Review or stronger",
        "cheats": e.mixed.cheats.iter().map(|(c, r)| cheat_row(*c, r)).collect::<Vec<_>>(),
        "honest": honest_rows(&honest),
        "smurf": [
            {
                "group": "smurf",
                "series": e.smurf[0].n,
                "flag_rate": round(e.smurf[0].flagged as f64 / e.smurf[0].n.max(1) as f64, 4),
                "median_first_flag_match": median(&e.smurf[0].first_match),
            },
            {
                "group": "honest_new_account",
                "series": e.smurf[1].n,
                "flag_rate": round(e.smurf[1].flagged as f64 / e.smurf[1].n.max(1) as f64, 4),
                "median_first_flag_match": median(&e.smurf[1].first_match),
            }
        ],
        "population": {
            "warmup_matches": info.sizes.warm,
            "brackets": e.population.as_ref().map(|p| p.brackets.len()),
            "stats_outlier_flags": {"honest": e.outlier_flags.0, "cheaters": e.outlier_flags.1},
            "stats_outlier_players": {"honest": e.outlier_players.0, "cheaters": e.outlier_players.1},
        },
        "roc": e.rocs.iter().map(|r| json!({
            "family": r.family,
            "score": r.score,
            "auc": round(r.auc, 4),
            "positives": r.positives,
            "negatives": r.negatives,
            "points_fpr_tpr_threshold": r.points,
        })).collect::<Vec<_>>(),
        "seq_model": seq_model_json(),
        "ensemble": {
            "groups": valkyr_core::trust::default_groups().iter().map(|g| json!({
                "group": g.name, "rules": g.rules, "cap": g.cap, "discount": g.discount,
            })).collect::<Vec<_>>(),
            "note": "correlated learned aim signals are combined as the strongest plus half of the others, capped, and count as one source for enforcement; mean_log_odds_by_source shows the end of match contribution per source",
        },
        "model": {
            "name": model.name,
            "version": model.version,
            "features": model.features,
            "bias": round(model.bias, 4),
            "importances": importances,
            "training": train,
        },
    })
}

fn md_cheats(t: &Table) -> String {
    let mut s = String::from(
        "| cheat | player matches | detection (Review+) | any flag | aim.seq fired | median TTD s | main rules |\n|---|---:|---:|---:|---:|---:|---|\n",
    );
    for (c, r) in &t.cheats {
        let mut rules: Vec<(&String, &usize)> = r.rules.iter().collect();
        rules.sort_by(|a, b| b.1.cmp(a.1));
        let top: Vec<String> = rules
            .iter()
            .take(3)
            .map(|(k, v)| format!("{} ({})", k, v))
            .collect();
        s.push_str(&format!(
            "| {} | {} | {:.1}% | {:.1}% | {:.1}% | {} | {} |\n",
            c.name(),
            r.n,
            100.0 * r.review_rate(),
            100.0 * r.flag_rate(),
            100.0 * r.seq_fired as f64 / r.n.max(1) as f64,
            r.median_ttd().map_or("-".into(), |x| format!("{:.1}", x)),
            top.join(", ")
        ));
    }
    s
}

fn md_honest(t: &Table) -> String {
    let mut s = String::from(
        "| archetype | player matches | Review FP / 1000 | any flag / 1000 | rules that fired |\n|---|---:|---:|---:|---|\n",
    );
    let tot = t.honest_total();
    for (a, r) in t
        .honest
        .iter()
        .map(|(a, r)| (a.name(), r))
        .chain([("all", &tot)])
    {
        let rules: Vec<String> = r
            .rules
            .iter()
            .map(|(k, v)| format!("{} ({})", k, v))
            .collect();
        s.push_str(&format!(
            "| {} | {} | {:.1} | {:.1} | {} |\n",
            a,
            r.n,
            1000.0 * r.review_rate(),
            1000.0 * r.flag_rate(),
            if rules.is_empty() {
                "-".into()
            } else {
                rules.join(", ")
            }
        ));
    }
    s
}

/// The generated part of RESULTS.md.
pub fn results_md(e: &EvalOutput, model: &LogisticModel, info: &RunInfo) -> String {
    let honest = honest_combined(e);
    let mut s = String::new();
    s.push_str(&format!(
        "Command: `{}`\n\nMachine: {}. Runtime: {:.1} s. Base seed: {}. Matches last {:.0} s at {} Hz with 10 players.\n\n",
        info.command, info.machine, info.runtime_s, info.seed, info.sizes.duration_s, TICK_HZ
    ));
    s.push_str(&format!(
        "Runs: {} honest warm up matches for the population baselines, {} mixed matches (7 honest players and 3 cheaters each, \
         cheats and archetypes cycled), {} honest only matches, {} smurf series of {} matches. \
         Mixed match m uses seed mix({}, 0x10000000 + m), honest match m mix({}, 0x20000000 + m), warm up mix(mix({}, 0x30000000), 0xB00 + m).\n\n",
        info.sizes.warm, info.sizes.mixed, info.sizes.honest, info.sizes.smurf_series, info.sizes.smurf_len,
        info.seed, info.seed, info.seed
    ));
    s.push_str("### Detection per cheat\n\nDetection means the trust ledger reached Review or a stronger action. TTD is measured from the moment the cheat was switched on.\n\n");
    s.push_str(&md_cheats(&e.mixed));
    s.push_str("\n### Honest players\n\nMixed and honest only matches together.\n\n");
    s.push_str(&md_honest(&honest));
    s.push_str("\n### Smurf (opt in, `accounts.smurf = true`)\n\n| group | series | flagged | median match of first flag |\n|---|---:|---:|---:|\n");
    for (name, r) in [
        ("smurf (pro on a new account)", &e.smurf[0]),
        ("honest new accounts", &e.smurf[1]),
    ] {
        s.push_str(&format!(
            "| {} | {} | {:.1}% | {} |\n",
            name,
            r.n,
            100.0 * r.flagged as f64 / r.n.max(1) as f64,
            median(&r.first_match).map_or("-".into(), |x| format!("{:.0}", x))
        ));
    }
    s.push_str(&format!(
        "\n### Population baselines\n\n{} brackets after warm up. `stats.outlier` fired {} times on {} honest player matches and {} times on {} cheater player matches.\n",
        e.population.as_ref().map_or(0, |p| p.brackets.len()),
        e.outlier_flags.0,
        e.outlier_players.0,
        e.outlier_flags.1,
        e.outlier_players.1
    ));
    s.push_str("\n### ROC per detector family\n\nPositives are cheaters of the family, negatives every honest player. Scores are per player match.\n\n| family | score | AUC | positives | negatives |\n|---|---|---:|---:|---:|\n");
    for r in &e.rocs {
        s.push_str(&format!(
            "| {} | {} | {:.3} | {} | {} |\n",
            r.family, r.score, r.auc, r.positives, r.negatives
        ));
    }
    s.push_str(&seq_md());
    s.push_str(&format!(
        "\n### Aim model\n\n`crates/valkyr-core/models/aim.json`, {} v{}, logistic regression on standardized features.\n\n",
        model.name, model.version
    ));
    if let Some(t) = info.train.as_ref() {
        s.push_str(&format!(
            "Trained on {} aim cheaters and {} honest players, tested on {} and {} from disjoint seeds ({}). \
             Test AUC {:.3} (train {:.3}); boosted stumps (60 rounds) reach {:.3} on the same split. \
             The bias was shifted by {:.2} logits so the most aim-like honest training player sits two logits under the engine threshold {:.2}; \
             on the test set {} aim cheaters and {} honest players end the match above it.\n\n",
            t.counts[0].0, t.counts[0].1, t.counts[1].0, t.counts[1].1, t.seeds,
            t.logistic_auc, t.train_auc, t.stump_auc, t.bias_shift, ENGINE_THRESHOLD,
            t.test_cheat_over, t.test_honest_over
        ));
    }
    s.push_str("| feature | importance | weight |\n|---|---:|---:|\n");
    let w: BTreeMap<&str, f64> = model
        .features
        .iter()
        .map(String::as_str)
        .zip(model.weights.iter().copied())
        .collect();
    for (k, v) in model.feature_importance() {
        s.push_str(&format!(
            "| {} | {:.3} | {:+.3} |\n",
            k,
            v,
            w.get(k.as_str()).copied().unwrap_or(0.0)
        ));
    }
    s
}

const START: &str = "<!-- generated:start -->";
const END: &str = "<!-- generated:end -->";

/// Replaces the generated block of `path`, keeping the hand written rest.
pub fn write_generated(path: &Path, title: &str, body: &str) -> std::io::Result<()> {
    let old = std::fs::read_to_string(path).unwrap_or_default();
    let block = format!("{}\n{}{}", START, body, END);
    let new = match (old.find(START), old.find(END)) {
        (Some(a), Some(b)) if b > a => format!("{}{}{}", &old[..a], block, &old[b + END.len()..]),
        _ => format!("# {}\n\n{}\n", title, block),
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, new)
}

/// Writes JSON (pretty or compact) with a trailing newline.
pub fn write_json(path: &Path, v: &Value, pretty: bool) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut s = if pretty {
        serde_json::to_string_pretty(v)
    } else {
        serde_json::to_string(v)
    }
    .map_err(std::io::Error::other)?;
    s.push('\n');
    std::fs::write(path, s)
}

/// Roles of the demo match.
pub fn demo_roles() -> Vec<Role> {
    vec![
        Role::Honest(Archetype::Skilled),
        Role::Cheater(Cheat::BlatantAimbot, Archetype::Average),
        Role::Honest(Archetype::Average),
        Role::Honest(Archetype::Casual),
        Role::Cheater(Cheat::Speedhack, Archetype::Average),
        Role::Honest(Archetype::Pro),
        Role::Honest(Archetype::BadConnection),
        Role::Cheater(Cheat::Teleport, Archetype::Skilled),
        Role::Honest(Archetype::ScrollHopper),
        Role::Honest(Archetype::Average),
    ]
}

/// One demo match: tracks at about 10 Hz, arena, players and the verdicts
/// that carried flags or changed the action.
pub fn demo(arena: &Arena, seed: u64, duration_s: f64) -> Value {
    let mut sc = Scenario::new(seed, demo_roles(), duration_s);
    sc.track = true;
    sc.cheat_start_s = Some(8.0);
    let data = simulate(arena, &sc);
    let mut engine = Engine::default();
    engine.set_world(arena.world.clone());
    engine.set_aim_model(load_model());
    let mut log = Vec::new();
    let res = run_match(&mut engine, &data, Some(&mut log));
    let base = sc.time_base_ms as f64;
    let mut last: BTreeMap<u64, Action> = BTreeMap::new();
    let mut verdicts = Vec::new();
    for v in &log {
        let prev = last.get(&v.player).copied().unwrap_or(Action::None);
        if v.flags.is_empty() && v.action == prev {
            continue;
        }
        last.insert(v.player, v.action);
        let flag = v.flags.first();
        verdicts.push(json!({
            "t": round((v.server_time_ms as f64 - base) / 1000.0, 2),
            "player": v.player,
            "rule": flag.map(|f| f.rule.clone()),
            "summary": flag.map(|f| f.summary.clone()),
            "evidence": flag.map(|f| f.evidence.iter().map(|e| json!({
                "name": e.name,
                "observed": round(e.observed, 3),
                "limit": e.limit.map(|l| round(l, 3)),
                "unit": e.unit,
            })).collect::<Vec<_>>()),
            "probability": round(v.probability, 4),
            "trust": round(v.trust, 1),
            "action": format!("{:?}", v.action),
        }));
    }
    let players: Vec<Value> = data
        .players
        .iter()
        .zip(&res)
        .map(|(m, r)| {
            json!({
                "id": m.id,
                "name": format!("Player {}", m.id),
                "role": m.role.label(),
                "team": m.team,
                "final_action": format!("{:?}", r.max_action),
            })
        })
        .collect();
    let frames: Vec<Vec<[f64; 4]>> = data
        .track
        .iter()
        .map(|tr| {
            tr.iter()
                .map(|f| {
                    [
                        round(f[0], 2),
                        round(f[1], 2),
                        round(f[2], 2),
                        round(f[3], 1),
                    ]
                })
                .collect()
        })
        .collect();
    let r2 = |v: Vec<[f64; 5]>| -> Vec<[f64; 5]> {
        v.into_iter()
            .map(|r| {
                [
                    round(r[0], 2),
                    round(r[1], 2),
                    round(r[2], 2),
                    round(r[3], 2),
                    round(r[4], 2),
                ]
            })
            .collect()
    };
    json!({
        "generator": "valkyr-sim demo",
        "seed": seed,
        "duration_s": duration_s,
        "frame_format": ["t_s", "x", "z", "yaw_deg"],
        "arena": {
            "size": 64.0,
            "rects_format": ["x0", "z0", "x1", "z1", "height"],
            "colliders": r2(arena.rects()),
            "occluders": r2(arena.occluder_rects()),
        },
        "players": players,
        "frames": frames,
        "verdicts": verdicts,
    })
}

/// Small evaluation as plain text: `matches` mixed matches of 60 s.
pub fn quick(seed: u64, matches: usize) -> String {
    let arena = Arena::new();
    let model = load_model();
    let e = evaluate(&arena, &model, seed, &Sizes::small(matches.max(1)));
    format!(
        "valkyr-sim quick report: seed {}, {} mixed matches of 60 s (7 honest, 3 cheaters each)\n\n{}",
        seed,
        matches.max(1),
        e.mixed.text()
    )
}

/// The sequence model part of RESULTS.md.
pub fn seq_md() -> String {
    let Some(m) = valkyr_core::seq::default_model() else {
        return "\n### Sequence aim model\n\nNo bundled sequence model.\n".into();
    };
    let h = &m.metadata["held_out"];
    format!(
        "\n### Sequence aim model (`aim.seq`)\n\n`crates/valkyr-core/models/aim-seq.json`, {} v{}, a 1D temporal convolution network with {} parameters over {} input channels per tick, \
         scored on windows of {} ticks before and {} after each shot or target acquisition. Window scores are Platt calibrated, the mean of the top {:.0}% of a player's calibrated window log odds is the match aggregate, \
         and `aim.seq` fires when it reaches {:.2} after at least {} windows. Trained by `cargo run -p valkyr-train --release` on its own seeds (see `tools/valkyr-train/README.md`); \
         on the trainer's held out split the window AUC is {} and the player match AUC {}, with {} of {} honest player matches over the threshold \
         (full tables in `docs/data/ml-eval.json`). The `aim.seq fired` column above is measured in this evaluation, on seeds the model never saw.\n\n\
         Learned and statistical aim signals (`aim.model`, `aim.seq`, `stats.outlier`, `aim.outlier`, `aim.reaction`) form the `aim_learned` evidence group: \
         the strongest plus half of the others, capped at 4.5 log odds, counted as one source for enforcement. `mean_log_odds_by_source` in `docs/data/eval.json` \
         lists what every source contributed at match end.\n",
        m.name,
        m.version,
        m.parameters(),
        m.channels.len(),
        m.window.before,
        m.window.after,
        100.0 * m.aggregate.top_fraction,
        m.aggregate.threshold,
        m.aggregate.min_windows,
        h["window_auc"],
        h["player_match_auc"],
        h["honest_fp_at_threshold"],
        h["honest_player_matches"],
    )
}

/// Roles of the sequence model demo: player 1 honest skilled, player 2 a
/// cheater with `cheat` on a skilled hand, eight honest players around.
pub fn ml_demo_roles(cheat: Cheat) -> Vec<Role> {
    vec![
        Role::Honest(Archetype::Skilled),
        Role::Cheater(cheat, Archetype::Skilled),
        Role::Honest(Archetype::Average),
        Role::Honest(Archetype::Pro),
        Role::Honest(Archetype::Casual),
        Role::Honest(Archetype::Average),
        Role::Honest(Archetype::Skilled),
        Role::Honest(Archetype::ScrollHopper),
        Role::Honest(Archetype::Pro),
        Role::Honest(Archetype::Average),
    ]
}

/// Sequence model demo: two players side by side (1 honest, 2 cheater)
/// with their view angles, the angle to the nearest visible enemy, shots
/// and the live calibrated model scores, all computed by valkyr-core.
/// Returns the document and whether `aim.seq` fired for (honest, cheater).
pub fn ml_demo(arena: &Arena, seed: u64, duration_s: f64, cheat: Cheat) -> (Value, (bool, bool)) {
    use valkyr_core::math::{angles_of, wrap_deg};
    use valkyr_core::{Event, Vec3};
    let model = valkyr_core::seq::default_model();
    let mut sc = Scenario::new(seed, ml_demo_roles(cheat), duration_s);
    sc.cheat_start_s = Some(1.0);
    let data = simulate(arena, &sc);
    let mut engine = Engine::default();
    engine.set_world(arena.world.clone());
    engine.set_aim_model(load_model());
    engine.set_seq_model(model.clone());
    let ids = [1u64, 2u64];
    let mut pos: BTreeMap<u64, Vec3> = BTreeMap::new();
    let mut team: BTreeMap<u64, u32> = BTreeMap::new();
    let mut ticks: [Vec<Value>; 2] = [Vec::new(), Vec::new()];
    let mut frame_n = [0usize; 2];
    let mut shots: [Vec<Value>; 2] = [Vec::new(), Vec::new()];
    let mut flags: [Vec<Value>; 2] = [Vec::new(), Vec::new()];
    let mut scores = [Vec::new(), Vec::new()];
    let base = sc.time_base_ms as f64;
    let ts = |ms: u64| round((ms as f64 - base) / 1000.0, 2);
    let half_h = 0.9;
    for ev in &data.events {
        if let Event::MatchEnd(_) = ev {
            for (k, id) in ids.iter().enumerate() {
                scores[k] = engine.seq_scores(*id).to_vec();
            }
        }
        match ev {
            Event::Spawn(s) => {
                team.insert(s.player, s.team);
                pos.insert(s.player, s.position);
            }
            Event::Frame(f) => {
                pos.insert(f.player, f.position);
                if let Some(k) = ids.iter().position(|i| *i == f.player) {
                    frame_n[k] += 1;
                    if frame_n[k] % 2 == 0 {
                        let eye = f.position.add(Vec3::new(0.0, 1.6, 0.0));
                        let my_team = team.get(&f.player).copied().unwrap_or(0);
                        let nearest = pos
                            .iter()
                            .filter(|(id, _)| {
                                **id != f.player && team.get(id).copied().unwrap_or(0) != my_team
                            })
                            .map(|(_, p)| p.add(Vec3::new(0.0, half_h, 0.0)))
                            .filter(|c| {
                                eye.distance(*c) < 80.0 && arena.world.line_of_sight(eye, *c)
                            })
                            .map(|c| {
                                let (ty, tp) = angles_of(c.sub(eye));
                                (wrap_deg(ty - f.yaw), tp - f.pitch)
                            })
                            .min_by(|a, b| (a.0.hypot(a.1)).total_cmp(&b.0.hypot(b.1)));
                        ticks[k].push(json!([
                            ts(f.server_time_ms),
                            round(wrap_deg(f.yaw), 1),
                            round(f.pitch, 1),
                            nearest.map(|n| round(n.0, 1)),
                            nearest.map(|n| round(n.1, 1)),
                        ]));
                    }
                }
            }
            Event::Shot(s) => {
                if let Some(k) = ids.iter().position(|i| *i == s.player) {
                    shots[k].push(json!([ts(s.server_time_ms), u8::from(s.target.is_some())]));
                }
            }
            _ => {}
        }
        for v in engine.ingest(ev) {
            if let Some(k) = ids.iter().position(|i| *i == v.player) {
                for f in v.flags.iter().filter(|f| f.rule == "aim.seq") {
                    flags[k].push(json!({"t": ts(f.server_time_ms), "summary": f.summary}));
                }
            }
        }
    }
    let fired = (!flags[0].is_empty(), !flags[1].is_empty());
    let players: Vec<Value> = (0..2)
        .map(|k| {
            let logits: Vec<f64> = scores[k].iter().map(|s| s.logit).collect();
            let live: Vec<Value> = scores[k]
                .iter()
                .enumerate()
                .map(|(n, s)| {
                    let agg = model.as_ref().and_then(|m| {
                        m.aggregate
                            .aggregate(&logits[..=n], m.aggregate.min_windows)
                    });
                    json!([
                        ts(s.anchor_ms),
                        round(s.probability, 3),
                        agg.map(|a| round(a, 2)),
                        agg.and_then(|a| model.as_ref().map(|m| round(m.match_probability(a), 3))),
                    ])
                })
                .collect();
            json!({
                "id": ids[k],
                "role": sc.roles[k].label(),
                "ticks": ticks[k],
                "shots": shots[k],
                "scores": live,
                "flags": flags[k],
            })
        })
        .collect();
    let doc = json!({
        "generator": "valkyr-sim ml-demo",
        "seed": seed,
        "duration_s": duration_s,
        "cheat_start_s": 1.0,
        "model": model.as_ref().map(|m| json!({
            "name": m.name, "version": m.version, "parameters": m.parameters(),
            "threshold_log_odds": m.aggregate.threshold, "min_windows": m.aggregate.min_windows,
        })),
        "note": "every score was precomputed by the valkyr-core sequence model (Rust inference on the simulated server events); the page only plots it. Relative angles use server positions without lag compensation and are for display.",
        "selection": "first seed from 1 where aim.seq fires for the cheater and not for the honest player; see docs/data/ml-eval.json for rates over many matches",
        "tick_format": ["t_s", "yaw_deg", "pitch_deg", "nearest_enemy_rel_yaw_deg", "nearest_enemy_rel_pitch_deg"],
        "tick_downsample": 2,
        "tick_hz": TICK_HZ,
        "shot_format": ["t_s", "claimed_hit"],
        "score_format": ["anchor_t_s", "window_probability", "aggregate_log_odds", "match_probability"],
        "players": players,
    });
    (doc, fired)
}
