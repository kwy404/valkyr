//! Training (mini batch Adam with early stopping) and calibration (Platt
//! scaling). Deterministic: every batch is split into a fixed number of
//! chunks whose gradients are summed in chunk order, so the result does not
//! depend on how many threads ran them.

use crate::corpus::{Sample, Split};
use crate::net::{self, Work};
use crate::rng::Rng;
use std::collections::BTreeMap;
use valkyr_core::seq::{Layer, SeqModel, NUM_CHANNELS, WINDOW_LEN};

/// Optimizer settings.
#[derive(Clone, Debug)]
pub struct TrainConfig {
    /// Most passes over the training windows.
    pub epochs: usize,
    /// Windows per step.
    pub batch: usize,
    /// Adam step size.
    pub lr: f32,
    /// L2 penalty on weights (not biases).
    pub weight_decay: f32,
    /// Epochs without a better validation loss before stopping.
    pub patience: usize,
    /// Shuffling and initialization seed.
    pub seed: u64,
    /// Gradient chunks per batch (fixed for determinism).
    pub chunks: usize,
    /// Worker threads.
    pub threads: usize,
    /// Global gradient norm clip.
    pub clip: f32,
}

impl Default for TrainConfig {
    fn default() -> Self {
        TrainConfig {
            epochs: 40,
            batch: 128,
            lr: 2e-3,
            weight_decay: 1e-4,
            patience: 6,
            seed: 1,
            chunks: 8,
            threads: 8,
            clip: 5.0,
        }
    }
}

/// One epoch of the training log.
#[derive(Clone, Debug)]
pub struct EpochLog {
    /// Epoch number (1 based).
    pub epoch: usize,
    /// Mean weighted training loss.
    pub train_loss: f64,
    /// Mean weighted validation loss.
    pub val_loss: f64,
}

/// Per channel mean and standard deviation over the valid rows of the
/// training windows.
pub fn normalization(split: &Split) -> (Vec<f32>, Vec<f32>) {
    let mut sum = [0f64; NUM_CHANNELS];
    let mut sq = [0f64; NUM_CHANNELS];
    let mut n = 0f64;
    for s in &split.samples {
        let w = &s.window;
        for t in w.valid_from.min(WINDOW_LEN)..WINDOW_LEN {
            for ch in 0..NUM_CHANNELS {
                let v = w.data[t * NUM_CHANNELS + ch] as f64;
                sum[ch] += v;
                sq[ch] += v * v;
            }
            n += 1.0;
        }
    }
    let n = n.max(1.0);
    let mean: Vec<f32> = sum.iter().map(|s| (s / n) as f32).collect();
    let std: Vec<f32> = (0..NUM_CHANNELS)
        .map(|ch| {
            let m = sum[ch] / n;
            let var = (sq[ch] / n - m * m).max(0.0);
            (var.sqrt().max(1e-3)) as f32
        })
        .collect();
    (mean, std)
}

/// Weights that give both classes half of the total mass and every
/// positive kind (cheat type) the same share of the positive half.
pub fn balanced_weights(split: &Split) -> Vec<f32> {
    let mut mass: BTreeMap<(bool, &str), f64> = BTreeMap::new();
    for s in &split.samples {
        let kind = if s.label {
            split.groups[s.group].kind.as_str()
        } else {
            "negative"
        };
        *mass.entry((s.label, kind)).or_insert(0.0) += s.weight as f64;
    }
    let kinds_pos = mass.keys().filter(|k| k.0).count().max(1) as f64;
    let n = split.samples.len() as f64;
    split
        .samples
        .iter()
        .map(|s| {
            let kind = if s.label {
                split.groups[s.group].kind.as_str()
            } else {
                "negative"
            };
            let share = if s.label { 0.5 / kinds_pos } else { 0.5 };
            let m = mass[&(s.label, kind)].max(1e-9);
            (s.weight as f64 * n * share / m) as f32
        })
        .collect()
}

fn bce(z: f32, y: bool) -> (f64, f32) {
    // Loss and gradient of log(1 + exp(z)) - y z.
    let zf = z as f64;
    let loss = if zf > 0.0 {
        zf + (-zf).exp().ln_1p()
    } else {
        zf.exp().ln_1p()
    } - if y { zf } else { 0.0 };
    let p = 1.0 / (1.0 + (-zf).exp());
    (loss, (p - if y { 1.0 } else { 0.0 }) as f32)
}

/// Raw outputs of the training network for every sample.
pub fn predict(layers: &[Layer], norm: &SeqModel, samples: &[Sample], threads: usize) -> Vec<f32> {
    let n = samples.len();
    let per = n.div_ceil(threads.max(1)).max(1);
    let mut out = vec![0f32; n];
    std::thread::scope(|s| {
        for (k, chunk) in out.chunks_mut(per).enumerate() {
            s.spawn(move || {
                let mut w = Work::default();
                let mut x = Vec::new();
                for (j, o) in chunk.iter_mut().enumerate() {
                    norm.normalize_into(&samples[k * per + j].window, None, &mut x);
                    *o = net::forward(layers, &x, &mut w);
                }
            });
        }
    });
    out
}

fn weighted_loss(z: &[f32], samples: &[Sample], weights: &[f32]) -> f64 {
    let mut tot = 0.0;
    let mut wsum = 0.0;
    for ((zi, s), w) in z.iter().zip(samples).zip(weights) {
        tot += *w as f64 * bce(*zi, s.label).0;
        wsum += *w as f64;
    }
    tot / wsum.max(1e-9)
}

/// Trains `layers` in place and returns the log. The best weights by
/// validation loss are kept.
pub fn train(
    layers: &mut [Layer],
    norm: &SeqModel,
    train: &Split,
    val: &Split,
    cfg: &TrainConfig,
) -> Vec<EpochLog> {
    let tw = balanced_weights(train);
    let vw = balanced_weights(val);
    let mut params = net::flatten(layers);
    let decay = net::decay_mask(layers);
    let np = params.len();
    let (mut m, mut v) = (vec![0f32; np], vec![0f32; np]);
    let (b1, b2, eps) = (0.9f32, 0.999f32, 1e-8f32);
    let mut step = 0i32;
    let mut rng = Rng::new(cfg.seed ^ 0x7EA1_0000);
    let mut order: Vec<usize> = (0..train.samples.len()).collect();
    let mut best = (f64::INFINITY, params.clone(), 0usize);
    let mut log = Vec::new();
    let chunks = cfg.chunks.max(1);
    let threads = cfg.threads.clamp(1, chunks);
    for epoch in 1..=cfg.epochs {
        rng.shuffle(&mut order);
        let mut ep_loss = 0.0;
        let mut ep_w = 0.0;
        for batch in order.chunks(cfg.batch.max(1)) {
            net::unflatten(layers, &params);
            let lay: &[Layer] = layers;
            let per = batch.len().div_ceil(chunks).max(1);
            let parts: Vec<&[usize]> = batch.chunks(per).collect();
            let mut results: Vec<(usize, Vec<f32>, f64, f64)> = Vec::new();
            std::thread::scope(|s| {
                let handles: Vec<_> = (0..threads)
                    .map(|tid| {
                        let parts = &parts;
                        let tw = &tw;
                        s.spawn(move || {
                            let mut res = Vec::new();
                            let mut w = Work::default();
                            let mut x = Vec::new();
                            for (ci, part) in parts.iter().enumerate() {
                                if ci % threads != tid {
                                    continue;
                                }
                                let mut g = vec![0f32; np];
                                let (mut loss, mut wsum) = (0.0, 0.0);
                                for &i in part.iter() {
                                    let smp = &train.samples[i];
                                    norm.normalize_into(&smp.window, None, &mut x);
                                    let z = net::forward(lay, &x, &mut w);
                                    let (l, d) = bce(z, smp.label);
                                    let wi = tw[i];
                                    loss += wi as f64 * l;
                                    wsum += wi as f64;
                                    net::backward(lay, &mut w, d * wi, &mut g);
                                }
                                res.push((ci, g, loss, wsum));
                            }
                            res
                        })
                    })
                    .collect();
                for h in handles {
                    results.extend(h.join().expect("worker"));
                }
            });
            results.sort_by_key(|r| r.0);
            let mut g = vec![0f32; np];
            let mut wsum = 0.0;
            for (_, gi, l, ws) in &results {
                for (a, b) in g.iter_mut().zip(gi) {
                    *a += b;
                }
                ep_loss += l;
                ep_w += ws;
                wsum += ws;
            }
            let inv = 1.0 / (wsum.max(1e-9) as f32);
            let mut norm2 = 0f32;
            for (k, gk) in g.iter_mut().enumerate() {
                *gk *= inv;
                if decay[k] {
                    *gk += cfg.weight_decay * params[k];
                }
                norm2 += *gk * *gk;
            }
            let gn = norm2.sqrt();
            if gn > cfg.clip {
                let k = cfg.clip / gn;
                g.iter_mut().for_each(|x| *x *= k);
            }
            step += 1;
            let c1 = 1.0 - b1.powi(step);
            let c2 = 1.0 - b2.powi(step);
            for k in 0..np {
                m[k] = b1 * m[k] + (1.0 - b1) * g[k];
                v[k] = b2 * v[k] + (1.0 - b2) * g[k] * g[k];
                let mh = m[k] / c1;
                let vh = v[k] / c2;
                params[k] -= cfg.lr * mh / (vh.sqrt() + eps);
            }
        }
        net::unflatten(layers, &params);
        let zv = predict(layers, norm, &val.samples, cfg.threads);
        let val_loss = weighted_loss(&zv, &val.samples, &vw);
        let train_loss = ep_loss / ep_w.max(1e-9);
        log.push(EpochLog {
            epoch,
            train_loss,
            val_loss,
        });
        eprintln!(
            "epoch {:>2}: train loss {:.4}, validation loss {:.4}",
            epoch, train_loss, val_loss
        );
        if val_loss < best.0 {
            best = (val_loss, params.clone(), epoch);
        } else if epoch >= best.2 + cfg.patience {
            break;
        }
    }
    net::unflatten(layers, &best.1);
    log
}

/// Fits Platt scaling `p = sigmoid(a * s + b)` by Newton steps on the
/// weighted log loss. Returns `(a, b)`.
pub fn platt(scores: &[f64], labels: &[bool], weights: &[f64]) -> (f64, f64) {
    let (mut a, mut b) = (1.0f64, 0.0f64);
    for _ in 0..100 {
        let (mut ga, mut gb, mut haa, mut hab, mut hbb) = (0.0, 0.0, 1e-9, 0.0, 1e-9);
        for ((s, y), w) in scores.iter().zip(labels).zip(weights) {
            let z = a * s + b;
            let p = 1.0 / (1.0 + (-z).exp());
            let r = w * (p - if *y { 1.0 } else { 0.0 });
            ga += r * s;
            gb += r;
            let h = w * p * (1.0 - p);
            haa += h * s * s;
            hab += h * s;
            hbb += h;
        }
        // Small ridge keeps the step finite on separable data.
        let (haa, hbb) = (haa + 1e-6, hbb + 1e-6);
        let det = haa * hbb - hab * hab;
        if det.abs() < 1e-18 {
            break;
        }
        let da = (hbb * ga - hab * gb) / det;
        let db = (haa * gb - hab * ga) / det;
        let (na, nb) = (a - da.clamp(-5.0, 5.0), b - db.clamp(-5.0, 5.0));
        let done = (na - a).abs() < 1e-10 && (nb - b).abs() < 1e-10;
        a = na;
        b = nb;
        if done {
            break;
        }
    }
    (a, b)
}

/// Class balanced weights (each class sums to half of the count).
pub fn class_balanced(labels: &[bool]) -> Vec<f64> {
    let n = labels.len() as f64;
    let pos = labels.iter().filter(|l| **l).count() as f64;
    let neg = n - pos;
    labels
        .iter()
        .map(|l| {
            if pos == 0.0 || neg == 0.0 {
                1.0
            } else if *l {
                n / (2.0 * pos)
            } else {
                n / (2.0 * neg)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platt_recovers_a_known_mapping() {
        let mut rng = Rng::new(4);
        let mut s = Vec::new();
        let mut y = Vec::new();
        for _ in 0..20_000 {
            let x = rng.unit() * 8.0 - 4.0;
            let p = 1.0 / (1.0 + (-(2.0 * x - 1.0)).exp());
            s.push(x);
            y.push(rng.unit() < p);
        }
        let w = vec![1.0; s.len()];
        let (a, b) = platt(&s, &y, &w);
        assert!(
            (a - 2.0).abs() < 0.15 && (b + 1.0).abs() < 0.15,
            "{} {}",
            a,
            b
        );
    }
}
