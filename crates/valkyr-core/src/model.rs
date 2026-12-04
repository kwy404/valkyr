//! Transparent scoring models.
//!
//! Two model families are provided, both fully inspectable:
//!
//! * [`LogisticModel`]: logistic regression on standardized inputs. Every
//!   prediction is broken down into one additive contribution per feature.
//! * [`StumpModel`]: gradient boosted decision stumps (depth one trees)
//!   trained with log loss. Each stump looks at a single feature, so the
//!   score still decomposes exactly into per feature contributions.
//!
//! Training is deterministic (no randomness, fixed iteration order) and the
//! models serialize to plain JSON so they can be reviewed and versioned.
//! Evaluation helpers ([`roc`], [`auc`], [`confusion_at`]) are included.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Smallest scale used when standardizing inputs.
pub const SCALE_FLOOR: f64 = 1e-9;

/// Numerically stable logistic function.
fn sigmoid(z: f64) -> f64 {
    if z >= 0.0 {
        1.0 / (1.0 + (-z).exp())
    } else {
        let e = z.exp();
        e / (1.0 + e)
    }
}

/// Contribution of one feature to a prediction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Contribution {
    /// Feature name.
    pub feature: String,
    /// Raw input value (the training mean when the feature was missing).
    pub value: f64,
    /// Standardized input (`(value - mean) / scale`). Stump models have no
    /// standardization and report the raw value here.
    pub standardized: f64,
    /// Model weight. For stump models this is the number of stumps that
    /// use the feature.
    pub weight: f64,
    /// Additive contribution to the logit.
    pub contribution: f64,
}

/// Result of scoring one sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prediction {
    /// Probability of the positive class (cheating).
    pub probability: f64,
    /// Log odds: `bias + sum(contribution)`.
    pub logit: f64,
    /// Intercept term of the logit.
    pub bias: f64,
    /// Per feature contributions sorted by absolute contribution, largest
    /// first (ties broken by feature name).
    pub contributions: Vec<Contribution>,
    /// Features that were absent or not finite in the input.
    pub missing: Vec<String>,
}

impl Prediction {
    fn build(bias: f64, mut contributions: Vec<Contribution>, missing: Vec<String>) -> Self {
        contributions.sort_by(|a, b| {
            b.contribution
                .abs()
                .total_cmp(&a.contribution.abs())
                .then_with(|| a.feature.cmp(&b.feature))
        });
        let logit = bias + contributions.iter().map(|c| c.contribution).sum::<f64>();
        Self {
            probability: sigmoid(logit),
            logit,
            bias,
            contributions,
            missing,
        }
    }

    /// The `n` largest contributions.
    #[must_use]
    pub fn top(&self, n: usize) -> &[Contribution] {
        &self.contributions[..n.min(self.contributions.len())]
    }
}

/// Options for [`LogisticModel::train`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrainOptions {
    /// Number of full batch gradient steps.
    pub epochs: u32,
    /// Step size.
    pub learning_rate: f64,
    /// L2 penalty on the weights (not the bias).
    pub l2: f64,
    /// Weight classes inversely to their frequency.
    pub balance_classes: bool,
}

impl Default for TrainOptions {
    fn default() -> Self {
        Self {
            epochs: 400,
            learning_rate: 0.1,
            l2: 1e-3,
            balance_classes: true,
        }
    }
}

/// Logistic regression on standardized inputs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogisticModel {
    /// Model name.
    pub name: String,
    /// Model version, bump on every retrain that ships.
    pub version: u32,
    /// Feature names, in input order.
    pub features: Vec<String>,
    /// Weight per standardized feature.
    pub weights: Vec<f64>,
    /// Intercept.
    pub bias: f64,
    /// Mean per feature used for standardization.
    pub means: Vec<f64>,
    /// Scale per feature used for standardization (floored at
    /// [`SCALE_FLOOR`]).
    pub scales: Vec<f64>,
}

/// Reads input `i`, treating out of range and non finite values as missing.
fn input(x: &[f64], i: usize) -> Option<f64> {
    x.get(i).copied().filter(|v| v.is_finite())
}

/// Per feature mean and population standard deviation over finite values.
/// Constant features get a scale of 1.
fn column_stats(samples: &[Vec<f64>], d: usize) -> (Vec<f64>, Vec<f64>) {
    let mut means = vec![0.0; d];
    let mut scales = vec![1.0; d];
    for j in 0..d {
        let col: Vec<f64> = samples.iter().filter_map(|s| input(s, j)).collect();
        if col.is_empty() {
            continue;
        }
        let n = col.len() as f64;
        let m = col.iter().sum::<f64>() / n;
        let var = col.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / n;
        means[j] = m;
        let sd = var.sqrt();
        scales[j] = if sd > SCALE_FLOOR { sd } else { 1.0 };
    }
    (means, scales)
}

/// Per sample weights so each class carries half the total weight.
fn class_weights(labels: &[bool], balance: bool) -> Vec<f64> {
    let n = labels.len() as f64;
    let pos = labels.iter().filter(|l| **l).count() as f64;
    let neg = n - pos;
    labels
        .iter()
        .map(|l| {
            if !balance || pos == 0.0 || neg == 0.0 {
                1.0
            } else if *l {
                n / (2.0 * pos)
            } else {
                n / (2.0 * neg)
            }
        })
        .collect()
}

impl LogisticModel {
    /// Standardized value of feature `i`, or `None` when missing.
    fn standardize(&self, i: usize, x: Option<f64>) -> Option<f64> {
        let v = x?;
        let m = self.means.get(i).copied().unwrap_or(0.0);
        let s = self.scales.get(i).copied().unwrap_or(1.0).max(SCALE_FLOOR);
        Some((v - m) / s)
    }

    fn predict_inputs(&self, get: impl Fn(usize) -> Option<f64>) -> Prediction {
        let mut contributions = Vec::with_capacity(self.features.len());
        let mut missing = Vec::new();
        for (i, name) in self.features.iter().enumerate() {
            let w = self.weights.get(i).copied().unwrap_or(0.0);
            let mean = self.means.get(i).copied().unwrap_or(0.0);
            let raw = get(i);
            match self.standardize(i, raw) {
                Some(z) => contributions.push(Contribution {
                    feature: name.clone(),
                    value: raw.unwrap_or(mean),
                    standardized: z,
                    weight: w,
                    contribution: w * z,
                }),
                None => {
                    missing.push(name.clone());
                    contributions.push(Contribution {
                        feature: name.clone(),
                        value: mean,
                        standardized: 0.0,
                        weight: w,
                        contribution: 0.0,
                    });
                }
            }
        }
        Prediction::build(self.bias, contributions, missing)
    }

    /// Scores a sample given in feature order. Entries beyond the end of
    /// `x` or not finite are treated as missing (replaced by the mean).
    #[must_use]
    pub fn predict(&self, x: &[f64]) -> Prediction {
        self.predict_inputs(|i| input(x, i))
    }

    /// Scores a sample given by feature name. Absent features are replaced
    /// by their mean, contribute 0 and are listed in `missing`.
    #[must_use]
    pub fn predict_named(&self, x: &BTreeMap<String, f64>) -> Prediction {
        self.predict_inputs(|i| x.get(&self.features[i]).copied().filter(|v| v.is_finite()))
    }

    /// Trains a model with deterministic full batch gradient descent on
    /// standardized inputs. Samples shorter than `features` or with non
    /// finite entries use the mean for those entries. Only the first
    /// `min(samples.len(), labels.len())` pairs are used.
    #[must_use]
    pub fn train(
        name: &str,
        features: Vec<String>,
        samples: &[Vec<f64>],
        labels: &[bool],
        options: &TrainOptions,
    ) -> LogisticModel {
        let d = features.len();
        let n = samples.len().min(labels.len());
        let samples = &samples[..n];
        let labels = &labels[..n];
        let (means, scales) = column_stats(samples, d);
        let mut model = LogisticModel {
            name: name.to_string(),
            version: 1,
            features,
            weights: vec![0.0; d],
            bias: 0.0,
            means,
            scales,
        };
        if n == 0 {
            return model;
        }
        let xs: Vec<Vec<f64>> = samples
            .iter()
            .map(|s| {
                (0..d)
                    .map(|j| model.standardize(j, input(s, j)).unwrap_or(0.0))
                    .collect()
            })
            .collect();
        let cw = class_weights(labels, options.balance_classes);
        let total_w: f64 = cw.iter().sum();
        let mut grad = vec![0.0; d];
        for _ in 0..options.epochs {
            grad.iter_mut().for_each(|g| *g = 0.0);
            let mut grad_b = 0.0;
            for ((x, y), w) in xs.iter().zip(labels).zip(&cw) {
                let z = model.bias
                    + x.iter()
                        .zip(&model.weights)
                        .map(|(a, b)| a * b)
                        .sum::<f64>();
                let err = w * (sigmoid(z) - if *y { 1.0 } else { 0.0 });
                for (g, xi) in grad.iter_mut().zip(x) {
                    *g += err * xi;
                }
                grad_b += err;
            }
            for (wj, g) in model.weights.iter_mut().zip(&grad) {
                *wj -= options.learning_rate * (g / total_w + options.l2 * *wj);
            }
            model.bias -= options.learning_rate * grad_b / total_w;
        }
        model
    }

    /// Features ranked by absolute weight (on the standardized scale),
    /// largest first.
    #[must_use]
    pub fn feature_importance(&self) -> Vec<(String, f64)> {
        let mut v: Vec<(String, f64)> = self
            .features
            .iter()
            .zip(&self.weights)
            .map(|(f, w)| (f.clone(), w.abs()))
            .collect();
        sort_importance(&mut v);
        v
    }

    /// Serializes the model to pretty JSON.
    ///
    /// # Errors
    /// Returns the serializer error (only possible for non finite numbers).
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Parses a model from JSON and checks that the vectors have matching
    /// lengths.
    ///
    /// # Errors
    /// Returns a description of the parse or validation failure.
    pub fn from_json(s: &str) -> Result<LogisticModel, String> {
        let m: LogisticModel = serde_json::from_str(s).map_err(|e| e.to_string())?;
        let d = m.features.len();
        if m.weights.len() != d || m.means.len() != d || m.scales.len() != d {
            return Err(format!(
                "inconsistent model: {} features, {} weights, {} means, {} scales",
                d,
                m.weights.len(),
                m.means.len(),
                m.scales.len()
            ));
        }
        Ok(m)
    }
}

fn sort_importance(v: &mut [(String, f64)]) {
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
}

/// One decision stump: `left` when `x[feature] <= threshold`, else `right`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stump {
    /// Index of the feature tested.
    pub feature: usize,
    /// Split threshold.
    pub threshold: f64,
    /// Output (already scaled by the learning rate) when `x <= threshold`.
    pub left: f64,
    /// Output when `x > threshold`.
    pub right: f64,
    /// Loss reduction proxy achieved by this split during training.
    pub gain: f64,
}

/// Gradient boosted decision stumps for binary classification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StumpModel {
    /// Model name.
    pub name: String,
    /// Model version.
    pub version: u32,
    /// Feature names, in input order.
    pub features: Vec<String>,
    /// Initial log odds (prior).
    pub base_score: f64,
    /// Fitted stumps in training order.
    pub stumps: Vec<Stump>,
}

/// L2 regularization applied to leaf values.
const LEAF_LAMBDA: f64 = 1.0;
/// Number of quantile cut points tried per feature.
const CANDIDATE_CUTS: usize = 32;

/// Distinct candidate thresholds from the feature's empirical quantiles.
fn candidate_thresholds(col: &[f64]) -> Vec<f64> {
    let mut v: Vec<f64> = col.iter().copied().filter(|x| x.is_finite()).collect();
    if v.len() < 2 {
        return Vec::new();
    }
    v.sort_by(f64::total_cmp);
    let mut out: Vec<f64> = Vec::new();
    for k in 1..CANDIDATE_CUTS {
        let idx = (k * (v.len() - 1)) / CANDIDATE_CUTS;
        let lo = v[idx];
        // Cut halfway to the next larger value so the split is clean.
        if let Some(hi) = v[idx..].iter().copied().find(|x| *x > lo) {
            let t = lo + (hi - lo) / 2.0;
            if out.last().copied().unwrap_or(f64::NEG_INFINITY) < t {
                out.push(t);
            }
        }
    }
    out
}

impl StumpModel {
    /// Trains `rounds` stumps with Newton steps on the log loss, shrunk by
    /// `learning_rate`. Candidate thresholds come from feature quantiles,
    /// the search order is fixed, so training is deterministic. Missing or
    /// non finite inputs follow the left branch during training and
    /// contribute nothing at prediction time.
    #[must_use]
    pub fn train(
        name: &str,
        features: Vec<String>,
        samples: &[Vec<f64>],
        labels: &[bool],
        rounds: u32,
        learning_rate: f64,
    ) -> StumpModel {
        let d = features.len();
        let n = samples.len().min(labels.len());
        let samples = &samples[..n];
        let labels = &labels[..n];
        let pos = labels.iter().filter(|l| **l).count() as f64;
        let prior = ((pos + 0.5) / (n as f64 + 1.0)).clamp(1e-6, 1.0 - 1e-6);
        let base_score = (prior / (1.0 - prior)).ln();
        let mut model = StumpModel {
            name: name.to_string(),
            version: 1,
            features,
            base_score,
            stumps: Vec::new(),
        };
        if n == 0 {
            return model;
        }
        let cols: Vec<Vec<f64>> = (0..d)
            .map(|j| {
                samples
                    .iter()
                    .map(|s| input(s, j).unwrap_or(f64::NAN))
                    .collect()
            })
            .collect();
        let cuts: Vec<Vec<f64>> = cols.iter().map(|c| candidate_thresholds(c)).collect();
        let ys: Vec<f64> = labels.iter().map(|l| if *l { 1.0 } else { 0.0 }).collect();
        let mut scores = vec![base_score; n];
        for _ in 0..rounds {
            let g: Vec<f64> = scores
                .iter()
                .zip(&ys)
                .map(|(s, y)| y - sigmoid(*s))
                .collect();
            let h: Vec<f64> = scores
                .iter()
                .map(|s| {
                    let p = sigmoid(*s);
                    (p * (1.0 - p)).max(1e-12)
                })
                .collect();
            let g_total: f64 = g.iter().sum();
            let h_total: f64 = h.iter().sum();
            let base_gain = g_total * g_total / (h_total + LEAF_LAMBDA);
            let mut best: Option<Stump> = None;
            for (j, col) in cols.iter().enumerate() {
                for &t in &cuts[j] {
                    let (mut gl, mut hl) = (0.0, 0.0);
                    for ((x, gi), hi) in col.iter().zip(&g).zip(&h) {
                        if x.is_nan() || *x <= t {
                            gl += gi;
                            hl += hi;
                        }
                    }
                    let (gr, hr) = (g_total - gl, h_total - hl);
                    let gain =
                        gl * gl / (hl + LEAF_LAMBDA) + gr * gr / (hr + LEAF_LAMBDA) - base_gain;
                    if gain > best.as_ref().map_or(f64::NEG_INFINITY, |b| b.gain) {
                        best = Some(Stump {
                            feature: j,
                            threshold: t,
                            left: learning_rate * gl / (hl + LEAF_LAMBDA),
                            right: learning_rate * gr / (hr + LEAF_LAMBDA),
                            gain,
                        });
                    }
                }
            }
            let Some(stump) = best else { break };
            if stump.gain <= 1e-12 {
                break;
            }
            for (s, x) in scores.iter_mut().zip(&cols[stump.feature]) {
                *s += if *x > stump.threshold {
                    stump.right
                } else {
                    stump.left
                };
            }
            model.stumps.push(stump);
        }
        model
    }

    fn predict_inputs(&self, get: impl Fn(usize) -> Option<f64>) -> Prediction {
        let d = self.features.len();
        let mut sums = vec![0.0; d];
        let mut counts = vec![0.0; d];
        let values: Vec<Option<f64>> = (0..d).map(&get).collect();
        for s in &self.stumps {
            if s.feature >= d {
                continue;
            }
            counts[s.feature] += 1.0;
            if let Some(v) = values[s.feature] {
                sums[s.feature] += if v > s.threshold { s.right } else { s.left };
            }
        }
        let mut missing = Vec::new();
        let contributions = self
            .features
            .iter()
            .enumerate()
            .map(|(j, f)| {
                let v = values[j];
                if v.is_none() {
                    missing.push(f.clone());
                }
                let raw = v.unwrap_or(0.0);
                Contribution {
                    feature: f.clone(),
                    value: raw,
                    standardized: raw,
                    weight: counts[j],
                    contribution: sums[j],
                }
            })
            .collect();
        Prediction::build(self.base_score, contributions, missing)
    }

    /// Scores a sample given in feature order. Missing or non finite
    /// entries contribute 0 and are listed in `missing`.
    #[must_use]
    pub fn predict(&self, x: &[f64]) -> Prediction {
        self.predict_inputs(|i| input(x, i))
    }

    /// Scores a sample given by feature name.
    #[must_use]
    pub fn predict_named(&self, x: &BTreeMap<String, f64>) -> Prediction {
        self.predict_inputs(|i| x.get(&self.features[i]).copied().filter(|v| v.is_finite()))
    }

    /// Total split gain per feature, largest first. Features never used
    /// are listed with 0.
    #[must_use]
    pub fn feature_importance(&self) -> Vec<(String, f64)> {
        let mut gains = vec![0.0; self.features.len()];
        for s in &self.stumps {
            if let Some(g) = gains.get_mut(s.feature) {
                *g += s.gain.max(0.0);
            }
        }
        let mut v: Vec<(String, f64)> = self.features.iter().cloned().zip(gains).collect();
        sort_importance(&mut v);
        v
    }

    /// Serializes the model to pretty JSON.
    ///
    /// # Errors
    /// Returns the serializer error (only possible for non finite numbers).
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Parses a model from JSON and checks stump feature indices.
    ///
    /// # Errors
    /// Returns a description of the parse or validation failure.
    pub fn from_json(s: &str) -> Result<StumpModel, String> {
        let m: StumpModel = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if let Some(bad) = m.stumps.iter().find(|s| s.feature >= m.features.len()) {
            return Err(format!("stump uses unknown feature index {}", bad.feature));
        }
        Ok(m)
    }
}

/// One point of a ROC curve.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RocPoint {
    /// Scores `>= threshold` are classified positive.
    pub threshold: f64,
    /// True positive rate.
    pub tpr: f64,
    /// False positive rate.
    pub fpr: f64,
}

/// ROC curve with one point per distinct score, sorted by threshold
/// descending. Non finite scores are skipped. Rates are 0 when a class is
/// absent.
#[must_use]
pub fn roc(scores: &[f64], labels: &[bool]) -> Vec<RocPoint> {
    let mut pairs: Vec<(f64, bool)> = scores
        .iter()
        .copied()
        .zip(labels.iter().copied())
        .filter(|(s, _)| s.is_finite())
        .collect();
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
    let p = pairs.iter().filter(|(_, l)| *l).count() as f64;
    let n = pairs.len() as f64 - p;
    let rate = |k: f64, total: f64| if total > 0.0 { k / total } else { 0.0 };
    let mut out = Vec::new();
    let (mut tp, mut fp) = (0.0, 0.0);
    let mut i = 0;
    while i < pairs.len() {
        let t = pairs[i].0;
        while i < pairs.len() && pairs[i].0 == t {
            if pairs[i].1 {
                tp += 1.0;
            } else {
                fp += 1.0;
            }
            i += 1;
        }
        out.push(RocPoint {
            threshold: t,
            tpr: rate(tp, p),
            fpr: rate(fp, n),
        });
    }
    out
}

/// Area under the ROC curve via the Mann Whitney U statistic, with tied
/// scores counted as one half. Returns 0.5 when a class is absent.
#[must_use]
pub fn auc(scores: &[f64], labels: &[bool]) -> f64 {
    let mut pairs: Vec<(f64, bool)> = scores
        .iter()
        .copied()
        .zip(labels.iter().copied())
        .filter(|(s, _)| s.is_finite())
        .collect();
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let p = pairs.iter().filter(|(_, l)| *l).count() as f64;
    let n = pairs.len() as f64 - p;
    if p == 0.0 || n == 0.0 {
        return 0.5;
    }
    let mut rank_sum = 0.0;
    let mut i = 0;
    while i < pairs.len() {
        let mut j = i;
        while j < pairs.len() && pairs[j].0 == pairs[i].0 {
            j += 1;
        }
        // Ranks i+1 ..= j share the average rank.
        let avg = (i + 1 + j) as f64 / 2.0;
        rank_sum += avg * pairs[i..j].iter().filter(|(_, l)| *l).count() as f64;
        i = j;
    }
    (rank_sum - p * (p + 1.0) / 2.0) / (p * n)
}

/// Confusion matrix at one threshold.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Confusion {
    /// True positives.
    pub tp: u64,
    /// False positives.
    pub fp: u64,
    /// True negatives.
    pub tn: u64,
    /// False negatives.
    pub fn_: u64,
}

impl Confusion {
    /// Fraction of correct classifications (0 when empty).
    #[must_use]
    pub fn accuracy(&self) -> f64 {
        let total = self.tp + self.fp + self.tn + self.fn_;
        if total == 0 {
            0.0
        } else {
            (self.tp + self.tn) as f64 / total as f64
        }
    }

    /// `tp / (tp + fp)` (0 when nothing was flagged).
    #[must_use]
    pub fn precision(&self) -> f64 {
        let d = self.tp + self.fp;
        if d == 0 {
            0.0
        } else {
            self.tp as f64 / d as f64
        }
    }

    /// `tp / (tp + fn)` (0 when there are no positives).
    #[must_use]
    pub fn recall(&self) -> f64 {
        let d = self.tp + self.fn_;
        if d == 0 {
            0.0
        } else {
            self.tp as f64 / d as f64
        }
    }

    /// `fp / (fp + tn)` (0 when there are no negatives).
    #[must_use]
    pub fn false_positive_rate(&self) -> f64 {
        let d = self.fp + self.tn;
        if d == 0 {
            0.0
        } else {
            self.fp as f64 / d as f64
        }
    }
}

/// Confusion matrix when scores `>= threshold` are classified positive.
/// Non finite scores are classified negative.
#[must_use]
pub fn confusion_at(scores: &[f64], labels: &[bool], threshold: f64) -> Confusion {
    let mut c = Confusion::default();
    for (s, l) in scores.iter().zip(labels) {
        let flagged = s.is_finite() && *s >= threshold;
        match (flagged, *l) {
            (true, true) => c.tp += 1,
            (true, false) => c.fp += 1,
            (false, false) => c.tn += 1,
            (false, true) => c.fn_ += 1,
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    struct SplitMix64(u64);
    impl SplitMix64 {
        fn next_u64(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
        fn unit(&mut self) -> f64 {
            (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    fn names() -> Vec<String> {
        vec!["aim".to_string(), "noise".to_string(), "react".to_string()]
    }

    /// Cheaters have high aim and low reaction time; noise is irrelevant.
    fn dataset(seed: u64, n: usize) -> (Vec<Vec<f64>>, Vec<bool>) {
        let mut rng = SplitMix64(seed);
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for i in 0..n {
            let cheat = i % 4 == 0;
            let aim = if cheat { 0.7 } else { 0.3 } + rng.unit() * 0.2;
            let react = if cheat { 120.0 } else { 220.0 } + rng.unit() * 60.0;
            xs.push(vec![aim, rng.unit() * 10.0, react]);
            ys.push(cheat);
        }
        (xs, ys)
    }

    fn accuracy(preds: &[f64], ys: &[bool]) -> f64 {
        confusion_at(preds, ys, 0.5).accuracy()
    }

    #[test]
    fn logistic_learns_separable_data() {
        let (xs, ys) = dataset(1, 400);
        let m = LogisticModel::train("t", names(), &xs, &ys, &TrainOptions::default());
        let (tx, ty) = dataset(2, 400);
        let probs: Vec<f64> = tx.iter().map(|x| m.predict(x).probability).collect();
        assert!(accuracy(&probs, &ty) > 0.97);
        assert!(auc(&probs, &ty) > 0.99);
        assert!(m.weights[0] > 0.0 && m.weights[2] < 0.0);
        let imp = m.feature_importance();
        assert_eq!(imp.last().unwrap().0, "noise");
    }

    #[test]
    fn logistic_is_deterministic() {
        let (xs, ys) = dataset(3, 200);
        let a = LogisticModel::train("t", names(), &xs, &ys, &TrainOptions::default());
        let b = LogisticModel::train("t", names(), &xs, &ys, &TrainOptions::default());
        assert_eq!(a, b);
    }

    #[test]
    fn contributions_sum_to_logit() {
        let (xs, ys) = dataset(4, 200);
        let m = LogisticModel::train("t", names(), &xs, &ys, &TrainOptions::default());
        let p = m.predict(&xs[0]);
        let sum: f64 = p.contributions.iter().map(|c| c.contribution).sum();
        assert!((p.bias + sum - p.logit).abs() < 1e-12);
        assert!((sigmoid(p.logit) - p.probability).abs() < 1e-12);
        for w in p.contributions.windows(2) {
            assert!(w[0].contribution.abs() >= w[1].contribution.abs());
        }
        assert_eq!(p.top(1).len(), 1);
        assert_eq!(p.top(10).len(), 3);
        assert!(p.missing.is_empty());
    }

    #[test]
    fn named_prediction_and_missing() {
        let (xs, ys) = dataset(5, 200);
        let m = LogisticModel::train("t", names(), &xs, &ys, &TrainOptions::default());
        let mut named = BTreeMap::new();
        named.insert("aim".to_string(), xs[0][0]);
        named.insert("noise".to_string(), xs[0][1]);
        named.insert("react".to_string(), xs[0][2]);
        assert_eq!(m.predict_named(&named), m.predict(&xs[0]));
        named.remove("react");
        let p = m.predict_named(&named);
        assert_eq!(p.missing, vec!["react".to_string()]);
        let c = p
            .contributions
            .iter()
            .find(|c| c.feature == "react")
            .unwrap();
        assert_eq!(c.contribution, 0.0);
        assert_eq!(c.value, m.means[2]);
        let short = m.predict(&[xs[0][0], f64::NAN]);
        assert_eq!(
            short.missing,
            vec!["noise".to_string(), "react".to_string()]
        );
    }

    #[test]
    fn json_round_trip() {
        let (xs, ys) = dataset(6, 100);
        let m = LogisticModel::train("lr", names(), &xs, &ys, &TrainOptions::default());
        let s = m.to_json().unwrap();
        let back = LogisticModel::from_json(&s).unwrap();
        assert_eq!(back.features, m.features);
        let (x, y) = (back.predict(&xs[0]), m.predict(&xs[0]));
        assert!((x.logit - y.logit).abs() < 1e-12);
        assert!((back.bias - m.bias).abs() < 1e-12);
        assert!(LogisticModel::from_json("{").is_err());
        let mut bad = m.clone();
        bad.weights.pop();
        assert!(LogisticModel::from_json(&bad.to_json().unwrap()).is_err());
        let st = StumpModel::train("st", names(), &xs, &ys, 20, 0.3);
        let s = st.to_json().unwrap();
        let back = StumpModel::from_json(&s).unwrap();
        assert_eq!(back.stumps.len(), st.stumps.len());
        assert!((back.predict(&xs[1]).logit - st.predict(&xs[1]).logit).abs() < 1e-12);
        assert!(StumpModel::from_json("[]").is_err());
    }

    #[test]
    fn empty_training_is_safe() {
        let m = LogisticModel::train("e", names(), &[], &[], &TrainOptions::default());
        assert_eq!(m.weights, vec![0.0; 3]);
        assert!((m.predict(&[1.0, 2.0, 3.0]).probability - 0.5).abs() < 1e-12);
        let s = StumpModel::train("e", names(), &[], &[], 10, 0.1);
        assert!(s.stumps.is_empty());
    }

    #[test]
    fn stumps_learn_and_explain() {
        let (xs, ys) = dataset(7, 400);
        let m = StumpModel::train("st", names(), &xs, &ys, 60, 0.3);
        assert!(!m.stumps.is_empty());
        let (tx, ty) = dataset(8, 400);
        let probs: Vec<f64> = tx.iter().map(|x| m.predict(x).probability).collect();
        assert!(accuracy(&probs, &ty) > 0.95);
        assert!(auc(&probs, &ty) > 0.98);
        let p = m.predict(&tx[0]);
        let sum: f64 = p.contributions.iter().map(|c| c.contribution).sum();
        assert!((p.bias + sum - p.logit).abs() < 1e-9);
        let imp = m.feature_importance();
        assert_eq!(imp.len(), 3);
        assert_ne!(imp[0].0, "noise");
        let again = StumpModel::train("st", names(), &xs, &ys, 60, 0.3);
        assert_eq!(again, m);
        let mut named = BTreeMap::new();
        named.insert("aim".to_string(), tx[0][0]);
        let pn = m.predict_named(&named);
        assert_eq!(pn.missing, vec!["noise".to_string(), "react".to_string()]);
    }

    #[test]
    fn auc_perfect_inverse_random_and_ties() {
        let labels = [false, false, true, true];
        assert_eq!(auc(&[0.1, 0.2, 0.8, 0.9], &labels), 1.0);
        assert_eq!(auc(&[0.9, 0.8, 0.2, 0.1], &labels), 0.0);
        assert_eq!(auc(&[0.5, 0.5, 0.5, 0.5], &labels), 0.5);
        assert_eq!(auc(&[0.1, 0.2], &[true, true]), 0.5);
        let mut rng = SplitMix64(11);
        let scores: Vec<f64> = (0..4000).map(|_| rng.unit()).collect();
        let ys: Vec<bool> = (0..4000).map(|i| i % 2 == 0).collect();
        assert!((auc(&scores, &ys) - 0.5).abs() < 0.05);
    }

    #[test]
    fn roc_points() {
        let scores = [0.9, 0.8, 0.8, 0.3];
        let labels = [true, false, true, false];
        let r = roc(&scores, &labels);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].threshold, 0.9);
        assert_eq!((r[0].tpr, r[0].fpr), (0.5, 0.0));
        assert_eq!((r[1].tpr, r[1].fpr), (1.0, 0.5));
        assert_eq!((r[2].tpr, r[2].fpr), (1.0, 1.0));
    }

    #[test]
    fn confusion() {
        let c = confusion_at(
            &[0.9, 0.6, 0.4, 0.1, f64::NAN],
            &[true, false, true, false, true],
            0.5,
        );
        assert_eq!(
            c,
            Confusion {
                tp: 1,
                fp: 1,
                tn: 1,
                fn_: 2
            }
        );
        assert!((c.accuracy() - 0.4).abs() < 1e-12);
        assert!((c.precision() - 0.5).abs() < 1e-12);
        assert!((c.recall() - 1.0 / 3.0).abs() < 1e-12);
        assert!((c.false_positive_rate() - 0.5).abs() < 1e-12);
    }
}
