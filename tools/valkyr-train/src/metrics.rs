//! Held out evaluation helpers.

use crate::corpus::{Sample, Split};
use serde_json::{json, Value};
use valkyr_core::model::{auc, roc};
use valkyr_core::seq::{SeqModel, SeqScratch, NUM_CHANNELS};

/// Rounds to `d` decimals.
pub fn round(x: f64, d: i32) -> f64 {
    let k = 10f64.powi(d);
    (x * k).round() / k
}

/// Raw outputs of the bundled inference code for every sample, computed on
/// `threads` threads (each sample is independent, so the result does not
/// depend on the thread count).
pub fn raw_scores(model: &SeqModel, samples: &[Sample], threads: usize) -> Vec<f64> {
    let n = samples.len();
    let per = n.div_ceil(threads.max(1)).max(1);
    let mut out = vec![0f64; n];
    std::thread::scope(|s| {
        for (k, chunk) in out.chunks_mut(per).enumerate() {
            s.spawn(move || {
                let mut sc = SeqScratch::default();
                for (j, o) in chunk.iter_mut().enumerate() {
                    *o = model.raw(&samples[k * per + j].window, &mut sc);
                }
            });
        }
    });
    out
}

/// Downsampled ROC as `[fpr, tpr, threshold]` rows.
pub fn roc_points(scores: &[f64], labels: &[bool], max_points: usize) -> Vec<[f64; 3]> {
    let pts = roc(scores, labels);
    let step = (pts.len() / max_points.max(1)).max(1);
    let mut v: Vec<[f64; 3]> = pts
        .iter()
        .enumerate()
        .filter(|(k, _)| k % step == 0 || *k + 1 == pts.len())
        .map(|(_, p)| {
            [
                round(p.fpr, 5),
                round(p.tpr, 4),
                if p.threshold.is_finite() {
                    round(p.threshold, 3)
                } else {
                    -99.0
                },
            ]
        })
        .collect();
    v.dedup_by(|a, b| a[0] == b[0] && a[1] == b[1]);
    v
}

/// AUC as a JSON number (rounded).
pub fn auc_value(scores: &[f64], labels: &[bool]) -> f64 {
    round(auc(scores, labels), 4)
}

/// Reliability table of calibrated log odds against outcomes, with class
/// balanced weights (the calibration target): ten probability bins.
pub fn reliability(logits: &[f64], labels: &[bool]) -> Value {
    let w = crate::fit::class_balanced(labels);
    let mut bins = vec![(0.0f64, 0.0f64, 0.0f64, 0usize); 10];
    let (mut brier, mut ll, mut wsum) = (0.0, 0.0, 0.0);
    for ((l, y), wi) in logits.iter().zip(labels).zip(&w) {
        let p = 1.0 / (1.0 + (-l).exp());
        let k = ((p * 10.0) as usize).min(9);
        let yv = if *y { 1.0 } else { 0.0 };
        bins[k].0 += wi * p;
        bins[k].1 += wi * yv;
        bins[k].2 += wi;
        bins[k].3 += 1;
        brier += wi * (p - yv) * (p - yv);
        let pc = p.clamp(1e-9, 1.0 - 1e-9);
        ll -= wi * (yv * pc.ln() + (1.0 - yv) * (1.0 - pc).ln());
        wsum += wi;
    }
    let rows: Vec<Value> = bins
        .iter()
        .enumerate()
        .filter(|(_, b)| b.3 > 0)
        .map(|(k, b)| {
            json!({
                "bin": [k as f64 / 10.0, (k + 1) as f64 / 10.0],
                "windows": b.3,
                "mean_predicted": round(b.0 / b.2, 4),
                "observed_rate": round(b.1 / b.2, 4),
            })
        })
        .collect();
    json!({
        "weighting": "class balanced (each class half of the weight), the target of the calibration",
        "brier": round(brier / wsum.max(1e-9), 4),
        "log_loss": round(ll / wsum.max(1e-9), 4),
        "bins": rows,
    })
}

/// Mean occlusion attribution per channel over the highest scoring
/// windows of each kind, sorted by contribution.
pub fn attribution(
    model: &SeqModel,
    split: &Split,
    logits: &[f64],
    kinds: &[String],
    per_kind: usize,
) -> Value {
    let mut out = Vec::new();
    let mut sc = SeqScratch::default();
    for kind in kinds {
        let mut idx: Vec<usize> = (0..split.samples.len())
            .filter(|i| &split.groups[split.samples[*i].group].kind == kind)
            .collect();
        idx.sort_by(|a, b| logits[*b].total_cmp(&logits[*a]).then_with(|| a.cmp(b)));
        idx.truncate(per_kind);
        if idx.is_empty() {
            continue;
        }
        let mut sums = [0.0f64; NUM_CHANNELS];
        let names: Vec<String> = valkyr_core::seq::CHANNELS
            .iter()
            .map(|s| s.to_string())
            .collect();
        for i in &idx {
            for (name, c) in model.attribution(&split.samples[*i].window, &mut sc) {
                let k = names.iter().position(|n| *n == name).expect("channel");
                sums[k] += c;
            }
        }
        let mut rows: Vec<(String, f64)> = names
            .iter()
            .cloned()
            .zip(sums.iter().map(|s| s / idx.len() as f64))
            .collect();
        rows.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out.push(json!({
            "kind": kind,
            "windows": idx.len(),
            "channels": rows.iter().map(|(n, v)| json!({"channel": n, "mean_logit_drop": round(*v, 4)})).collect::<Vec<_>>(),
        }));
    }
    Value::Array(out)
}
