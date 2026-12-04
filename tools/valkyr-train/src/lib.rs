//! Training pipeline of the valkyr sequence aim model.
//!
//! 1. Corpus: seeded simulated matches are played through the real engine
//!    with window capture on; every window around a shot or a target
//!    acquisition is labelled by the simulator's ground truth (honest
//!    players and the four aim cheats; cheater windows before the cheat
//!    was switched on are dropped). Reviewer labelled recordings can be
//!    added to the training split (`--labels`). Train, validation and test
//!    use disjoint seeds.
//! 2. Training: hand written backward passes, Adam, mini batches shuffled
//!    by a seeded generator, early stopping on the validation loss.
//! 3. Calibration: Platt scaling of the window output on the validation
//!    split (class balanced, so the calibrated log odds read as a
//!    likelihood ratio), then the per match aggregation (share of top
//!    windows, threshold) is chosen on validation player matches.
//! 4. Evaluation on the held out test split with the inference code that
//!    ships in valkyr-core, after a JSON round trip of the model.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod corpus;
pub mod fit;
pub mod metrics;
pub mod net;
pub mod rng;

use corpus::{aim_roles, Split, AIM_CHEATS};
use metrics::round;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;
use valkyr_core::learning::DriftReference;
use valkyr_core::model::auc;
use valkyr_core::seq::{
    AggregateSpec, Calibration, Normalization, SeqConfig, SeqModel, SeqScratch, WindowSpec,
    CHANNELS, FORMAT, WINDOW_AFTER, WINDOW_BEFORE,
};
use valkyr_sim::arena::Arena;
use valkyr_sim::eval::{honest_roles, mixed_roles};
use valkyr_sim::profile::Cheat;

/// Default base seed (the one the bundled model was trained with).
pub const DEFAULT_SEED: u64 = 20_261_204;
/// Windows needed before the aggregate is used.
pub const MIN_WINDOWS: usize = 10;
/// Margin (log odds) above the most suspicious honest validation player.
pub const THRESHOLD_MARGIN: f64 = 0.25;

/// How much data each split gets.
#[derive(Clone, Copy, Debug)]
pub struct Sizes {
    /// Aim training matches (6 honest, 4 aim cheaters).
    pub train: usize,
    /// Aim validation matches.
    pub val_aim: usize,
    /// Honest only validation matches.
    pub val_honest: usize,
    /// Aim test matches.
    pub test_aim: usize,
    /// Honest only test matches.
    pub test_honest: usize,
    /// Mixed test matches (7 honest, 3 cheaters of every kind).
    pub test_mixed: usize,
    /// Match length in seconds.
    pub duration_s: f64,
}

impl Sizes {
    /// The run that produced the bundled model.
    pub fn full() -> Self {
        Sizes {
            train: 120,
            val_aim: 30,
            val_honest: 20,
            test_aim: 60,
            test_honest: 60,
            test_mixed: 64,
            duration_s: 90.0,
        }
    }
    /// A tiny run for tests.
    pub fn quick() -> Self {
        Sizes {
            train: 3,
            val_aim: 1,
            val_honest: 1,
            test_aim: 1,
            test_honest: 1,
            test_mixed: 1,
            duration_s: 25.0,
        }
    }
}

/// Run options.
#[derive(Clone, Debug)]
pub struct Options {
    /// Base seed.
    pub seed: u64,
    /// Data sizes.
    pub sizes: Sizes,
    /// Optimizer.
    pub train: fit::TrainConfig,
    /// Reviewer labels file (added to the training split).
    pub labels: Option<PathBuf>,
    /// Worker threads.
    pub threads: usize,
}

impl Options {
    /// Defaults for a seed.
    pub fn new(seed: u64) -> Self {
        let threads = std::thread::available_parallelism()
            .map_or(4, |n| n.get())
            .clamp(1, 8);
        Options {
            seed,
            sizes: Sizes::full(),
            train: fit::TrainConfig {
                seed,
                threads,
                ..fit::TrainConfig::default()
            },
            labels: None,
            threads,
        }
    }
}

/// Everything a run produced.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// The model (after a JSON round trip).
    pub model: SeqModel,
    /// Model file text.
    pub model_json: String,
    /// Evaluation document (`docs/data/ml-eval.json`).
    pub eval: Value,
    /// Drift reference (`models/drift-reference.json`).
    pub reference: DriftReference,
    /// Plain text summary.
    pub summary: String,
}

/// Root of the repository.
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn split_text(name: &str, s: &Split) -> String {
    let w = s.window_counts();
    let g = s.group_counts();
    let mut parts: Vec<String> = Vec::new();
    for (k, n) in &w {
        parts.push(format!("{} {}/{}", k, g[k], n));
    }
    format!(
        "{}: {} matches, {} windows; player matches/windows: {}\n",
        name,
        s.matches,
        s.samples.len(),
        parts.join(", ")
    )
}

fn counts_json(s: &Split) -> Value {
    json!({
        "matches": s.matches,
        "windows": s.samples.len(),
        "windows_by_kind": s.window_counts(),
        "player_matches_by_kind": s.group_counts(),
    })
}

/// Per group sequences of calibrated window log odds, in time order.
fn group_logits(split: &Split, logits: &[f64]) -> Vec<Vec<f64>> {
    split
        .groups
        .iter()
        .map(|g| g.windows.iter().map(|i| logits[*i]).collect())
        .collect()
}

/// Score of a player match: the largest aggregate the engine would see
/// at its checkpoints; below the window minimum it cannot fire.
fn group_score(spec: &AggregateSpec, seq: &[f64], check_every: usize) -> f64 {
    spec.max_over_checks(seq, MIN_WINDOWS, check_every)
        .unwrap_or(-spec.clip - 1.0)
}

/// Runs the whole pipeline.
///
/// # Errors
/// Unreadable labels or recordings.
pub fn run(opts: &Options) -> Result<Outcome, String> {
    let t0 = Instant::now();
    let arena = Arena::new();
    let sz = &opts.sizes;
    let th = opts.threads;
    let seed = opts.seed;
    let check_every = SeqConfig::default().check_every;
    let mut log = String::new();

    // Corpus.
    let sc = |salt: u64, n: usize, roles: fn(usize) -> Vec<valkyr_sim::profile::Role>| {
        corpus::scenarios(seed, salt, n, sz.duration_s, roles)
    };
    let mut train = corpus::simulate_split(&arena, &sc(0xA100_0000, sz.train, aim_roles), th);
    let sim_train_groups = train.groups.len();
    let mut reviewed = Value::Null;
    if let Some(p) = opts.labels.as_ref() {
        let r = corpus::from_labels(p)?;
        reviewed = json!({"file": p.display().to_string(), "recordings": r.matches,
            "player_matches": r.groups.len(), "windows": r.samples.len()});
        train.extend(r);
    }
    let mut val = corpus::simulate_split(&arena, &sc(0xA200_0000, sz.val_aim, aim_roles), th);
    val.extend(corpus::simulate_split(
        &arena,
        &sc(0xA300_0000, sz.val_honest, honest_roles),
        th,
    ));
    let mut test = corpus::simulate_split(&arena, &sc(0xA400_0000, sz.test_aim, aim_roles), th);
    test.extend(corpus::simulate_split(
        &arena,
        &sc(0xA500_0000, sz.test_honest, honest_roles),
        th,
    ));
    test.extend(corpus::simulate_split(
        &arena,
        &sc(0xA600_0000, sz.test_mixed, mixed_roles),
        th,
    ));
    // Only honest players and aim cheaters train and validate the model.
    let keep = |s: Split| -> Split {
        let mut out = Split {
            matches: s.matches,
            ..Split::default()
        };
        for g in &s.groups {
            if g.kind != "honest" && !g.label && !g.kind.starts_with("review:") {
                continue;
            }
            let gi = out.groups.len();
            let mut ng = g.clone();
            ng.windows.clear();
            for i in &g.windows {
                let mut smp = s.samples[*i].clone();
                smp.group = gi;
                ng.windows.push(out.samples.len());
                out.samples.push(smp);
            }
            out.groups.push(ng);
        }
        out
    };
    let train = keep(train);
    let val = keep(val);
    let data_s = t0.elapsed().as_secs_f64();
    log.push_str(&split_text("train", &train));
    log.push_str(&split_text("validation", &val));
    log.push_str(&split_text("test", &test));
    eprint!("{}", log);

    // Training.
    let (mean, std) = fit::normalization(&train);
    let mut model = SeqModel {
        format: FORMAT.into(),
        name: "aim-seq".into(),
        version: 1,
        channels: CHANNELS.iter().map(|s| s.to_string()).collect(),
        window: WindowSpec {
            before: WINDOW_BEFORE,
            after: WINDOW_AFTER,
        },
        norm: Normalization { mean, std },
        layers: net::architecture(seed),
        calibration: Calibration::default(),
        aggregate: AggregateSpec {
            min_windows: MIN_WINDOWS,
            ..AggregateSpec::default()
        },
        metadata: Value::Null,
    };
    let t1 = Instant::now();
    let norm_only = model.clone();
    let epochs = fit::train(&mut model.layers, &norm_only, &train, &val, &opts.train);
    let train_s = t1.elapsed().as_secs_f64();

    // Calibration on validation windows (core inference).
    let vraw = metrics::raw_scores(&model, &val.samples, th);
    let vy: Vec<bool> = val.samples.iter().map(|s| s.label).collect();
    let (a, b) = fit::platt(&vraw, &vy, &fit::class_balanced(&vy));
    model.calibration = Calibration {
        method: "platt".into(),
        a,
        b,
    };
    let vcal: Vec<f64> = vraw.iter().map(|r| model.calibrate(*r)).collect();
    let vseq = group_logits(&val, &vcal);

    // Aggregation choice on validation player matches.
    let mut choice: Option<(f64, f64, f64)> = None;
    let mut candidates = Vec::new();
    for frac in [0.5, 0.25, 1.0] {
        let spec = AggregateSpec {
            top_fraction: frac,
            ..model.aggregate.clone()
        };
        let scores: Vec<f64> = vseq
            .iter()
            .map(|s| group_score(&spec, s, check_every))
            .collect();
        let honest_max = val
            .groups
            .iter()
            .zip(&scores)
            .filter(|(g, _)| !g.label)
            .map(|(_, s)| *s)
            .fold(f64::NEG_INFINITY, f64::max);
        let thr = (honest_max + THRESHOLD_MARGIN).max(0.5);
        let pos: Vec<f64> = val
            .groups
            .iter()
            .zip(&scores)
            .filter(|(g, _)| g.label)
            .map(|(_, s)| *s)
            .collect();
        let tpr = pos.iter().filter(|s| **s >= thr).count() as f64 / pos.len().max(1) as f64;
        candidates.push(json!({"top_fraction": frac, "threshold": round(thr, 4), "validation_tpr": round(tpr, 4)}));
        if choice.map_or(true, |c| tpr > c.2) {
            choice = Some((frac, thr, tpr));
        }
    }
    let (frac, thr, _) = choice.expect("candidates");
    model.aggregate.top_fraction = frac;
    model.aggregate.threshold = round(thr, 4);
    let vscore: Vec<f64> = vseq
        .iter()
        .map(|s| group_score(&model.aggregate, s, check_every))
        .collect();
    let vgl: Vec<bool> = val.groups.iter().map(|g| g.label).collect();
    let (ma, mb) = fit::platt(&vscore, &vgl, &fit::class_balanced(&vgl));
    model.aggregate.match_calibration = Calibration {
        method: "platt".into(),
        a: ma,
        b: mb,
    };
    let v_honest = vgl.iter().filter(|l| !**l).count();
    let v_fp = vscore
        .iter()
        .zip(&vgl)
        .filter(|(s, l)| !**l && **s >= model.aggregate.threshold)
        .count();
    let v_pos = vgl.len() - v_honest;
    let v_tp = vscore
        .iter()
        .zip(&vgl)
        .filter(|(s, l)| **l && **s >= model.aggregate.threshold)
        .count();
    let fpr_bound = (v_fp as f64 + 1.0) / (v_honest as f64 + 2.0);
    let tpr_val = (v_tp as f64 + 0.5) / (v_pos as f64 + 1.0);
    let suggested_llr = round((tpr_val / fpr_bound).ln(), 3);

    // Round trip: evaluate exactly what ships.
    model.metadata = json!({"pending": true});
    let pre = model.to_json().map_err(|e| e.to_string())?;
    let model_rt = SeqModel::from_json(&pre)?;

    // Held out test.
    let traw = metrics::raw_scores(&model_rt, &test.samples, th);
    let tcal: Vec<f64> = traw.iter().map(|r| model_rt.calibrate(*r)).collect();
    let is_aim_kind = |k: &str| AIM_CHEATS.iter().any(|c| c.name() == k);
    // Window level: aim cheat windows against honest windows.
    let (mut ws, mut wy) = (Vec::new(), Vec::new());
    for (s, l) in test.samples.iter().zip(&tcal) {
        let kind = &test.groups[s.group].kind;
        if kind == "honest" || is_aim_kind(kind) {
            ws.push(*l);
            wy.push(kind != "honest");
        }
    }
    let honest_windows = wy.iter().filter(|y| !**y).count();
    let mut kinds: Vec<String> = test.group_counts().keys().cloned().collect();
    kinds.sort_by_key(|k| (k != "honest", !is_aim_kind(k), k.clone()));
    let window_auc_by_kind: BTreeMap<String, f64> = kinds
        .iter()
        .filter(|k| *k != "honest")
        .map(|k| {
            let (mut s, mut y) = (Vec::new(), Vec::new());
            for (smp, l) in test.samples.iter().zip(&tcal) {
                let gk = &test.groups[smp.group].kind;
                if gk == "honest" || gk == k {
                    s.push(*l);
                    y.push(gk == k);
                }
            }
            (k.clone(), metrics::auc_value(&s, &y))
        })
        .collect();
    let window_table: Vec<Value> = [0.5, 0.8, 0.9, 0.95, 0.99]
        .iter()
        .map(|p: &f64| {
            let l = (p / (1.0 - p)).ln();
            let fp = ws.iter().zip(&wy).filter(|(s, y)| !**y && **s >= l).count();
            let tpr: BTreeMap<String, f64> = kinds
                .iter()
                .filter(|k| *k != "honest")
                .map(|k| {
                    let v: Vec<f64> = test
                        .samples
                        .iter()
                        .zip(&tcal)
                        .filter(|(s, _)| &test.groups[s.group].kind == k)
                        .map(|(_, x)| *x)
                        .collect();
                    let hit = v.iter().filter(|x| **x >= l).count();
                    (k.clone(), round(hit as f64 / v.len().max(1) as f64, 4))
                })
                .collect();
            json!({
                "window_probability": p,
                "honest_windows_over": fp,
                "fp_per_1000_windows": round(1000.0 * fp as f64 / honest_windows.max(1) as f64, 2),
                "tpr_by_kind": tpr,
            })
        })
        .collect();

    // Player match level.
    let tseq = group_logits(&test, &tcal);
    let tscore: Vec<f64> = tseq
        .iter()
        .map(|s| group_score(&model_rt.aggregate, s, check_every))
        .collect();
    let (mut ps, mut py) = (Vec::new(), Vec::new());
    for (g, s) in test.groups.iter().zip(&tscore) {
        if g.kind == "honest" || is_aim_kind(&g.kind) {
            ps.push(*s);
            py.push(g.kind != "honest");
        }
    }
    let honest_players = py.iter().filter(|y| !**y).count();
    let chosen = model_rt.aggregate.threshold;
    let mut thresholds: Vec<f64> = [-1.0, -0.5, 0.0, 0.5, 1.0]
        .iter()
        .map(|d| round(chosen + d, 4))
        .collect();
    thresholds.extend([0.0, 1.0, 2.0, 3.0]);
    thresholds.sort_by(f64::total_cmp);
    thresholds.dedup();
    let player_table: Vec<Value> = thresholds
        .iter()
        .map(|thr| {
            let fp = ps
                .iter()
                .zip(&py)
                .filter(|(s, y)| !**y && **s >= *thr)
                .count();
            let tpr: BTreeMap<String, f64> = kinds
                .iter()
                .filter(|k| *k != "honest")
                .map(|k| {
                    let v: Vec<f64> = test
                        .groups
                        .iter()
                        .zip(&tscore)
                        .filter(|(g, _)| &g.kind == k)
                        .map(|(_, s)| *s)
                        .collect();
                    let hit = v.iter().filter(|s| **s >= *thr).count();
                    (k.clone(), round(hit as f64 / v.len().max(1) as f64, 4))
                })
                .collect();
            json!({
                "aggregate_threshold": thr,
                "chosen": (*thr - chosen).abs() < 1e-9,
                "honest_player_matches_over": fp,
                "fp_per_1000_player_matches": round(1000.0 * fp as f64 / honest_players.max(1) as f64, 2),
                "fp_per_1000_upper_95": round(1000.0 * upper95(fp, honest_players), 2),
                "tpr_by_kind": tpr,
            })
        })
        .collect();
    let player_auc_by_kind: BTreeMap<String, f64> = kinds
        .iter()
        .filter(|k| *k != "honest")
        .map(|k| {
            let (mut s, mut y) = (Vec::new(), Vec::new());
            for (g, sc) in test.groups.iter().zip(&tscore) {
                if g.kind == "honest" || &g.kind == k {
                    s.push(*sc);
                    y.push(&g.kind == k);
                }
            }
            (k.clone(), metrics::auc_value(&s, &y))
        })
        .collect();
    let window_auc = auc(&ws, &wy);
    let player_auc = auc(&ps, &py);
    let wins_per_player: Vec<f64> = test.groups.iter().map(|g| g.windows.len() as f64).collect();
    let below_min = test
        .groups
        .iter()
        .filter(|g| g.windows.len() < MIN_WINDOWS)
        .count();

    // Attribution.
    let attr_kinds: Vec<String> = kinds
        .iter()
        .filter(|k| *k == "honest" || is_aim_kind(k))
        .cloned()
        .collect();
    let attribution = metrics::attribution(&model_rt, &test, &tcal, &attr_kinds, 150);

    // Runtime of the shipped inference code.
    let mut scratch = SeqScratch::default();
    let n_time = test.samples.len().min(3000);
    let t2 = Instant::now();
    let mut acc = 0.0;
    for s in &test.samples[..n_time] {
        acc += model_rt.score(&s.window, &mut scratch).logit;
    }
    let ns_per_window = t2.elapsed().as_nanos() as f64 / n_time.max(1) as f64;
    let t3 = Instant::now();
    let n_attr = n_time.min(200);
    for s in &test.samples[..n_attr] {
        acc += model_rt.attribution(&s.window, &mut scratch)[0].1;
    }
    let ns_attr = t3.elapsed().as_nanos() as f64 / n_attr.max(1) as f64;
    std::hint::black_box(acc);

    // Drift reference: honest training players.
    let trraw = metrics::raw_scores(&model_rt, &train.samples, th);
    let trcal: Vec<f64> = trraw.iter().map(|r| model_rt.calibrate(*r)).collect();
    let mut ref_samples: BTreeMap<u32, BTreeMap<String, Vec<f64>>> = BTreeMap::new();
    for (g, seqv) in train
        .groups
        .iter()
        .zip(group_logits(&train, &trcal))
        .take(sim_train_groups)
    {
        if g.kind != "honest" {
            continue;
        }
        let b = ref_samples.entry(g.bracket).or_default();
        for (k, v) in &g.features {
            b.entry(k.clone()).or_default().push(*v);
        }
        if let Some(a) = model_rt
            .aggregate
            .max_over_checks(&seqv, MIN_WINDOWS, check_every)
        {
            b.entry("seq_max_aggregate".into()).or_default().push(a);
        }
    }
    let reference = DriftReference::from_samples(
        &format!(
            "honest players of the valkyr-train corpus, seed {}, train split",
            seed
        ),
        &ref_samples,
        10,
        21,
    );

    let best = epochs
        .iter()
        .min_by(|a, b| a.val_loss.total_cmp(&b.val_loss))
        .expect("epochs");
    let tc = &opts.train;
    let metadata = json!({
        "trainer": "tools/valkyr-train",
        "command": format!("cargo run -p valkyr-train --release -- --seed {}", seed),
        "seed": seed,
        "architecture": "conv1d(15->16,k5) relu avgpool2, conv1d(16->16,k5,d2) relu avgpool2, conv1d(16->16,k3,d2) relu, global mean+max, dense(32->16) relu, dense(16->1)",
        "parameters": model.parameters(),
        "label": "1 = window of an aim cheater after the cheat was switched on (blatant aimbot, humanized aimbot, low FOV assist, triggerbot); 0 = honest player",
        "seeds": {
            "train": format!("mix({}, 0xA1000000 + m), m < {}", seed, sz.train),
            "validation": format!("mix({}, 0xA2000000 + m), m < {}; honest only mix({}, 0xA3000000 + m), m < {}", seed, sz.val_aim, seed, sz.val_honest),
            "test": format!("mix({}, 0xA4000000 + m), m < {}; honest only mix({}, 0xA5000000 + m), m < {}; mixed mix({}, 0xA6000000 + m), m < {}", seed, sz.test_aim, seed, sz.test_honest, seed, sz.test_mixed),
            "match_seconds": sz.duration_s,
        },
        "data": {
            "train": counts_json(&train),
            "validation": counts_json(&val),
            "test": counts_json(&test),
            "reviewed_labels": reviewed,
        },
        "training": {
            "optimizer": "adam",
            "learning_rate": tc.lr,
            "batch": tc.batch,
            "weight_decay": tc.weight_decay,
            "max_epochs": tc.epochs,
            "patience": tc.patience,
            "epochs_run": epochs.len(),
            "best_epoch": best.epoch,
            "best_validation_loss": round(best.val_loss, 5),
            "class_weighting": "classes half each, aim cheat types equal shares of the positive half",
        },
        "calibration": "Platt scaling on validation windows, class balanced",
        "aggregate_selection": {
            "rule": format!("threshold = most suspicious honest validation player + {} log odds; top fraction with the best validation TPR", THRESHOLD_MARGIN),
            "candidates": candidates,
            "validation_honest_player_matches": v_honest,
            "validation_fp": v_fp,
            "validation_tpr": round(v_tp as f64 / v_pos.max(1) as f64, 4),
            "suggested_rule_llr": suggested_llr,
        },
        "held_out": {
            "window_auc": round(window_auc, 4),
            "player_match_auc": round(player_auc, 4),
            "honest_player_matches": honest_players,
            "honest_fp_at_threshold": player_table.iter().find(|r| r["chosen"] == true).map(|r| r["honest_player_matches_over"].clone()),
        },
    });
    model.metadata = metadata;
    let mut model_json = model.to_json().map_err(|e| e.to_string())?;
    model_json.push('\n');
    let model_final = SeqModel::from_json(&model_json)?;

    let tpr_chosen = player_table
        .iter()
        .find(|r| r["chosen"] == true)
        .map(|r| r["tpr_by_kind"].clone())
        .unwrap_or(Value::Null);
    let eval = json!({
        "generator": "valkyr-train",
        "command": format!("cargo run -p valkyr-train --release -- --seed {}", seed),
        "seed": seed,
        "machine": machine(),
        "runtime_s": {"data": round(data_s, 1), "training": round(train_s, 1), "total": round(t0.elapsed().as_secs_f64(), 1)},
        "model": {
            "name": model_final.name,
            "version": model_final.version,
            "format": FORMAT,
            "parameters": model_final.parameters(),
            "architecture": model_final.metadata["architecture"],
            "channels": CHANNELS,
            "window_ticks": {"before": WINDOW_BEFORE, "after": WINDOW_AFTER, "tick_hz": valkyr_sim::sim::TICK_HZ},
            "calibration": {"a": round(a, 5), "b": round(b, 5)},
            "aggregate": {
                "top_fraction": model_final.aggregate.top_fraction,
                "threshold_log_odds": model_final.aggregate.threshold,
                "min_windows": MIN_WINDOWS,
                "check_every": check_every,
                "match_calibration": {"a": round(ma, 5), "b": round(mb, 5)},
                "suggested_rule_llr": suggested_llr,
            },
        },
        "data": model_final.metadata["data"],
        "training": model_final.metadata["training"],
        "aggregate_selection": model_final.metadata["aggregate_selection"],
        "inference": {
            "ns_per_window": round(ns_per_window, 0),
            "ns_per_window_with_attribution": round(ns_attr, 0),
            "note": "single thread, release build, the valkyr-core inference code; attribution runs one extra pass per channel and only for evidence windows",
        },
        "held_out": {
            "note": "test split: seeds disjoint from training and validation; scores computed by valkyr-core after a JSON round trip of the model",
            "window": {
                "auc_aim_vs_honest": round(window_auc, 4),
                "auc_by_kind": window_auc_by_kind,
                "honest_windows": honest_windows,
                "roc_fpr_tpr_threshold": metrics::roc_points(&ws, &wy, 60),
                "calibration": metrics::reliability(&ws, &wy),
                "fp_table": window_table,
            },
            "player_match": {
                "score": "largest per match aggregate over the engine checkpoints (after 10 windows, then every 4)",
                "auc_aim_vs_honest": round(player_auc, 4),
                "auc_by_kind": player_auc_by_kind,
                "honest_player_matches": honest_players,
                "player_matches_below_min_windows": below_min,
                "median_windows_per_player_match": median(&wins_per_player),
                "roc_fpr_tpr_threshold": metrics::roc_points(&ps, &py, 60),
                "fp_table": player_table,
                "tpr_at_chosen_threshold": tpr_chosen,
            },
            "attribution": {
                "method": "occlusion: drop of the calibrated log odds when one channel is replaced by its training mean, averaged over the 150 highest scoring test windows of each kind",
                "by_kind": attribution,
            },
        },
    });
    let summary = format!(
        "{}model: {} parameters, best epoch {} of {}, train {:.1} s\n\
         calibration a {:.3} b {:.3}; aggregate top {:.2}, threshold {:.2}, suggested llr {:.2}\n\
         held out: window AUC {:.4}, player match AUC {:.4}, {} honest player matches\n\
         tpr at threshold: {}\ninference {:.0} ns per window ({:.0} ns with attribution)\n",
        log,
        model_final.parameters(),
        best.epoch,
        epochs.len(),
        train_s,
        a,
        b,
        frac,
        thr,
        suggested_llr,
        window_auc,
        player_auc,
        honest_players,
        tpr_chosen,
        ns_per_window,
        ns_attr
    );
    Ok(Outcome {
        model: model_final,
        model_json,
        eval,
        reference,
        summary,
    })
}

/// One sided 95% upper bound of a rate with `k` events in `n` trials
/// (Wilson score bound; `3 / n` style for zero events).
pub fn upper95(k: usize, n: usize) -> f64 {
    if n == 0 {
        return 1.0;
    }
    let (k, n) = (k as f64, n as f64);
    let z = 1.645f64;
    let p = k / n;
    let den = 1.0 + z * z / n;
    let c = p + z * z / (2.0 * n);
    let r = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt();
    ((c + r) / den).min(1.0)
}

fn median(v: &[f64]) -> Option<f64> {
    valkyr_sim::eval::median(v)
}

/// Machine description from `VALKYR_MACHINE`, else the processor id.
pub fn machine() -> String {
    valkyr_sim::report::machine()
}

/// Cheats that are not aim cheats but are reported per kind.
pub fn other_cheats() -> Vec<Cheat> {
    Cheat::MATCH
        .iter()
        .copied()
        .filter(|c| !c.is_aim())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upper_bound_is_sane() {
        assert!(upper95(0, 1000) > 0.002 && upper95(0, 1000) < 0.004);
        assert!(upper95(5, 100) > 0.05);
    }

    #[test]
    fn quick_run_is_deterministic_and_valid() {
        let mut o = Options::new(7);
        o.sizes = Sizes::quick();
        o.train.epochs = 2;
        o.threads = 2;
        o.train.threads = 2;
        let a = run(&o).expect("run");
        o.threads = 3;
        o.train.threads = 3;
        let b = run(&o).expect("run");
        assert_eq!(a.model_json, b.model_json, "thread count changed the model");
        a.model.validate().unwrap();
        assert!(a.eval["held_out"]["window"]["auc_aim_vs_honest"].is_number());
    }
}
