//! Population statistics used to compare a player against their peers.
//!
//! Everything in this module is streaming and constant memory per feature:
//! running moments (Welford), streaming quantiles (P-square), exponentially
//! weighted averages, and per skill bracket baselines built from them.
//! All containers are ordered maps so every output is deterministic.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Standard deviations (or robust spreads) below this are treated as zero.
pub const ZERO_SPREAD: f64 = 1e-12;

/// Smallest scale used as a denominator when computing scores.
pub const SCALE_FLOOR: f64 = 1e-6;

/// Distance between the 5th and 95th percentile of a standard normal
/// distribution, used to turn a percentile range into a robust scale.
pub const P05_P95_NORMAL_WIDTH: f64 = 3.29;

/// Running mean and variance using Welford's online algorithm.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Welford {
    /// Number of samples seen.
    pub n: u64,
    /// Running mean.
    pub mean: f64,
    /// Sum of squared deviations from the mean.
    pub m2: f64,
}

impl Welford {
    /// Creates an empty accumulator.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one sample. Non finite values are ignored.
    pub fn push(&mut self, x: f64) {
        if !x.is_finite() {
            return;
        }
        self.n += 1;
        let delta = x - self.mean;
        self.mean += delta / self.n as f64;
        let delta2 = x - self.mean;
        self.m2 += delta * delta2;
    }

    /// Number of samples seen.
    #[must_use]
    pub fn n(&self) -> u64 {
        self.n
    }

    /// Mean of the samples (0 when empty).
    #[must_use]
    pub fn mean(&self) -> f64 {
        self.mean
    }

    /// Sample variance (divides by n - 1), 0 when fewer than two samples.
    #[must_use]
    pub fn variance(&self) -> f64 {
        if self.n < 2 {
            0.0
        } else {
            (self.m2 / (self.n - 1) as f64).max(0.0)
        }
    }

    /// Sample standard deviation.
    #[must_use]
    pub fn std_dev(&self) -> f64 {
        self.variance().sqrt()
    }

    /// Merges another accumulator into this one using the parallel
    /// formula of Chan, Golub and LeVeque.
    pub fn merge(&mut self, other: &Welford) {
        if other.n == 0 {
            return;
        }
        if self.n == 0 {
            *self = other.clone();
            return;
        }
        let na = self.n as f64;
        let nb = other.n as f64;
        let n = na + nb;
        let delta = other.mean - self.mean;
        self.mean += delta * nb / n;
        self.m2 += other.m2 + delta * delta * na * nb / n;
        self.n += other.n;
    }
}

/// Streaming quantile estimator for a single probability, following the
/// P-square algorithm of Jain and Chlamtac (1985). Uses five markers and
/// constant memory regardless of the stream length.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct P2Quantile {
    /// Target probability in [0, 1].
    pub p: f64,
    /// Number of samples seen.
    pub count: u64,
    /// Marker heights (the first `count` entries hold raw samples while
    /// fewer than five samples have been seen).
    pub heights: [f64; 5],
    /// Actual marker positions (1 based).
    pub positions: [f64; 5],
    /// Desired marker positions.
    pub desired: [f64; 5],
    /// Increments of the desired positions per sample.
    pub increments: [f64; 5],
}

impl P2Quantile {
    /// Creates an estimator for probability `p` (clamped to [0, 1]).
    #[must_use]
    pub fn new(p: f64) -> Self {
        let p = if p.is_finite() {
            p.clamp(0.0, 1.0)
        } else {
            0.5
        };
        Self {
            p,
            count: 0,
            heights: [0.0; 5],
            positions: [1.0, 2.0, 3.0, 4.0, 5.0],
            desired: [1.0, 1.0 + 2.0 * p, 1.0 + 4.0 * p, 3.0 + 2.0 * p, 5.0],
            increments: [0.0, p / 2.0, p, (1.0 + p) / 2.0, 1.0],
        }
    }

    /// Number of samples seen.
    #[must_use]
    pub fn count(&self) -> u64 {
        self.count
    }

    /// Adds one sample. Non finite values are ignored.
    pub fn push(&mut self, x: f64) {
        if !x.is_finite() {
            return;
        }
        if self.count < 5 {
            self.heights[self.count as usize] = x;
            self.count += 1;
            if self.count == 5 {
                self.heights.sort_by(f64::total_cmp);
            }
            return;
        }
        self.count += 1;
        let q = &mut self.heights;
        let k = if x < q[0] {
            q[0] = x;
            0
        } else if x >= q[4] {
            q[4] = x;
            3
        } else {
            // q[0] <= x < q[4]: the cell is the last marker not above x.
            q[1..4].iter().take_while(|h| x >= **h).count()
        };
        for pos in self.positions.iter_mut().skip(k + 1) {
            *pos += 1.0;
        }
        for (d, inc) in self.desired.iter_mut().zip(self.increments.iter()) {
            *d += inc;
        }
        for i in 1..4 {
            let n = &self.positions;
            let d = self.desired[i] - n[i];
            if (d >= 1.0 && n[i + 1] - n[i] > 1.0) || (d <= -1.0 && n[i - 1] - n[i] < -1.0) {
                let s = d.signum();
                let candidate = self.parabolic(i, s);
                let q = &self.heights;
                let new_height = if q[i - 1] < candidate && candidate < q[i + 1] {
                    candidate
                } else {
                    self.linear(i, s)
                };
                self.heights[i] = new_height;
                self.positions[i] += s;
            }
        }
    }

    fn parabolic(&self, i: usize, d: f64) -> f64 {
        let q = &self.heights;
        let n = &self.positions;
        q[i] + d / (n[i + 1] - n[i - 1])
            * ((n[i] - n[i - 1] + d) * (q[i + 1] - q[i]) / (n[i + 1] - n[i])
                + (n[i + 1] - n[i] - d) * (q[i] - q[i - 1]) / (n[i] - n[i - 1]))
    }

    fn linear(&self, i: usize, d: f64) -> f64 {
        let q = &self.heights;
        let n = &self.positions;
        let j = if d > 0.0 { i + 1 } else { i - 1 };
        q[i] + d * (q[j] - q[i]) / (n[j] - n[i])
    }

    /// Current estimate, or `None` when no sample was seen. With fewer than
    /// five samples the exact quantile of the stored samples is returned
    /// (linear interpolation between order statistics).
    #[must_use]
    pub fn value(&self) -> Option<f64> {
        match self.count {
            0 => None,
            c if c < 5 => {
                let mut v: Vec<f64> = self.heights[..c as usize].to_vec();
                v.sort_by(f64::total_cmp);
                Some(interpolated_quantile(&v, self.p))
            }
            _ => Some(self.heights[2]),
        }
    }
}

/// Exact quantile of an already sorted slice with linear interpolation.
fn interpolated_quantile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let h = p * (sorted.len() - 1) as f64;
    let lo = h.floor() as usize;
    let hi = (lo + 1).min(sorted.len() - 1);
    sorted[lo] + (h - lo as f64) * (sorted[hi] - sorted[lo])
}

/// Exponentially weighted moving average.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ewma {
    /// Weight of the newest sample in (0, 1].
    pub alpha: f64,
    /// Current average, `None` before the first sample.
    pub value: Option<f64>,
    /// Number of samples seen.
    pub n: u64,
}

impl Ewma {
    /// Creates an average with smoothing factor `alpha`, clamped to
    /// [0.0001, 1]. Larger values react faster.
    #[must_use]
    pub fn new(alpha: f64) -> Self {
        let alpha = if alpha.is_finite() {
            alpha.clamp(1e-4, 1.0)
        } else {
            0.1
        };
        Self {
            alpha,
            value: None,
            n: 0,
        }
    }

    /// Adds a sample and returns the updated average. Non finite samples
    /// are ignored (the current value, or 0 when empty, is returned).
    pub fn push(&mut self, x: f64) -> f64 {
        if !x.is_finite() {
            return self.value.unwrap_or(0.0);
        }
        self.n += 1;
        let v = match self.value {
            None => x,
            Some(prev) => self.alpha * x + (1.0 - self.alpha) * prev,
        };
        self.value = Some(v);
        v
    }

    /// Current average.
    #[must_use]
    pub fn value(&self) -> Option<f64> {
        self.value
    }
}

/// Distribution summary of one feature in one bracket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BaselineSummary {
    /// Number of samples.
    pub n: u64,
    /// Mean.
    pub mean: f64,
    /// Sample standard deviation.
    pub std_dev: f64,
    /// Estimated 5th percentile.
    pub p05: Option<f64>,
    /// Estimated median.
    pub p50: Option<f64>,
    /// Estimated 95th percentile.
    pub p95: Option<f64>,
}

/// Baseline of one feature: moments plus three streaming percentiles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeatureBaseline {
    /// Running mean and variance.
    pub moments: Welford,
    /// 5th percentile estimator.
    pub p05: P2Quantile,
    /// Median estimator.
    pub p50: P2Quantile,
    /// 95th percentile estimator.
    pub p95: P2Quantile,
}

impl Default for FeatureBaseline {
    fn default() -> Self {
        Self::new()
    }
}

impl FeatureBaseline {
    /// Creates an empty baseline.
    #[must_use]
    pub fn new() -> Self {
        Self {
            moments: Welford::new(),
            p05: P2Quantile::new(0.05),
            p50: P2Quantile::new(0.5),
            p95: P2Quantile::new(0.95),
        }
    }

    /// Adds one sample. Non finite values are ignored.
    pub fn push(&mut self, x: f64) {
        if !x.is_finite() {
            return;
        }
        self.moments.push(x);
        self.p05.push(x);
        self.p50.push(x);
        self.p95.push(x);
    }

    /// Classic z score `(x - mean) / std`. Returns `None` when fewer than
    /// `min_n` samples were seen, when `x` is not finite, or when the
    /// standard deviation is essentially zero. The denominator is clamped
    /// to at least [`SCALE_FLOOR`].
    #[must_use]
    pub fn zscore(&self, x: f64, min_n: u64) -> Option<f64> {
        if self.moments.n < min_n.max(2) || !x.is_finite() {
            return None;
        }
        let sd = self.moments.std_dev();
        if !sd.is_finite() || sd < ZERO_SPREAD {
            return None;
        }
        Some((x - self.moments.mean) / sd.max(SCALE_FLOOR))
    }

    /// Robust z score `(x - p50) / ((p95 - p05) / 3.29)`, less sensitive to
    /// outliers in the population (including other cheaters). Same `None`
    /// rules as [`FeatureBaseline::zscore`].
    #[must_use]
    pub fn robust_z(&self, x: f64, min_n: u64) -> Option<f64> {
        if self.moments.n < min_n.max(2) || !x.is_finite() {
            return None;
        }
        let (lo, mid, hi) = (self.p05.value()?, self.p50.value()?, self.p95.value()?);
        let spread = (hi - lo) / P05_P95_NORMAL_WIDTH;
        if !spread.is_finite() || spread < ZERO_SPREAD {
            return None;
        }
        Some((x - mid) / spread.max(SCALE_FLOOR))
    }

    /// Summary of the distribution.
    #[must_use]
    pub fn summary(&self) -> BaselineSummary {
        BaselineSummary {
            n: self.moments.n,
            mean: self.moments.mean,
            std_dev: self.moments.std_dev(),
            p05: self.p05.value(),
            p50: self.p50.value(),
            p95: self.p95.value(),
        }
    }
}

/// Maps a rating to a skill bracket: `floor(rating / width)`, clamped at 0.
/// A non positive or non finite width yields bracket 0.
#[must_use]
pub fn bracket_of(rating: f64, width: f64) -> u32 {
    if !rating.is_finite() || !width.is_finite() || width <= 0.0 {
        return 0;
    }
    let b = (rating / width).floor();
    if b <= 0.0 {
        0
    } else if b >= f64::from(u32::MAX) {
        u32::MAX
    } else {
        b as u32
    }
}

/// Per bracket, per feature population baselines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PopulationStats {
    /// Minimum number of samples before scores are produced.
    pub min_samples: u64,
    /// Baselines keyed by bracket then feature name.
    pub brackets: BTreeMap<u32, BTreeMap<String, FeatureBaseline>>,
}

impl PopulationStats {
    /// Creates empty statistics that only score once a baseline holds at
    /// least `min_samples` samples.
    #[must_use]
    pub fn new(min_samples: u64) -> Self {
        Self {
            min_samples,
            brackets: BTreeMap::new(),
        }
    }

    /// Adds one observation of `feature` in `bracket`.
    pub fn observe(&mut self, bracket: u32, feature: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        self.brackets
            .entry(bracket)
            .or_default()
            .entry(feature.to_string())
            .or_default()
            .push(value);
    }

    /// Adds one observation for every feature in `features`.
    pub fn observe_all(&mut self, bracket: u32, features: &BTreeMap<String, f64>) {
        for (name, value) in features {
            self.observe(bracket, name, *value);
        }
    }

    /// Baseline of a feature in a bracket.
    #[must_use]
    pub fn baseline(&self, bracket: u32, feature: &str) -> Option<&FeatureBaseline> {
        self.brackets.get(&bracket)?.get(feature)
    }

    /// z score of `value` against the bracket baseline.
    #[must_use]
    pub fn zscore(&self, bracket: u32, feature: &str, value: f64) -> Option<f64> {
        self.baseline(bracket, feature)?
            .zscore(value, self.min_samples)
    }

    /// z scores for every feature that has a usable baseline. Features
    /// without one are left out.
    #[must_use]
    pub fn zscores(&self, bracket: u32, features: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
        features
            .iter()
            .filter_map(|(name, v)| Some((name.clone(), self.zscore(bracket, name, *v)?)))
            .collect()
    }

    /// Number of brackets that have at least one baseline.
    #[must_use]
    pub fn bracket_count(&self) -> usize {
        self.brackets.len()
    }
}

/// Smoothed per account feature history (one update per match).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccountHistory {
    /// Number of matches folded in.
    pub matches: u32,
    /// Moving average per feature.
    pub features: BTreeMap<String, Ewma>,
    /// Smoothing factor used for new features.
    pub alpha: f64,
}

impl AccountHistory {
    /// Creates an empty history with smoothing factor `alpha`.
    #[must_use]
    pub fn new(alpha: f64) -> Self {
        Self {
            matches: 0,
            features: BTreeMap::new(),
            alpha,
        }
    }

    /// Folds in the features of one match.
    pub fn update(&mut self, features: &BTreeMap<String, f64>) {
        self.matches = self.matches.saturating_add(1);
        for (name, value) in features {
            let alpha = self.alpha;
            self.features
                .entry(name.clone())
                .or_insert_with(|| Ewma::new(alpha))
                .push(*value);
        }
    }

    /// Smoothed value of one feature.
    #[must_use]
    pub fn value(&self, feature: &str) -> Option<f64> {
        self.features.get(feature)?.value()
    }

    /// Smoothed values of every feature seen so far.
    #[must_use]
    pub fn snapshot(&self) -> BTreeMap<String, f64> {
        self.features
            .iter()
            .filter_map(|(k, e)| Some((k.clone(), e.value()?)))
            .collect()
    }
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
        fn normal(&mut self) -> f64 {
            // Irwin-Hall approximation, deterministic.
            (0..12).map(|_| self.unit()).sum::<f64>() - 6.0
        }
    }

    fn close(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() <= eps
    }

    #[test]
    fn welford_matches_two_pass() {
        let data = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        let mut w = Welford::new();
        for x in data {
            w.push(x);
        }
        let mean = data.iter().sum::<f64>() / 8.0;
        let var = data.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 7.0;
        assert_eq!(w.n(), 8);
        assert!(close(w.mean(), 5.0, 1e-12));
        assert!(close(w.variance(), var, 1e-12));
        assert!(close(w.std_dev(), var.sqrt(), 1e-12));
    }

    #[test]
    fn welford_small_and_non_finite() {
        let mut w = Welford::new();
        assert_eq!(w.variance(), 0.0);
        w.push(3.0);
        w.push(f64::NAN);
        w.push(f64::INFINITY);
        assert_eq!(w.n(), 1);
        assert_eq!(w.variance(), 0.0);
    }

    #[test]
    fn welford_merge_equals_sequential() {
        let mut rng = SplitMix64(7);
        let data: Vec<f64> = (0..1000).map(|_| rng.normal() * 3.0 + 10.0).collect();
        let mut all = Welford::new();
        let mut a = Welford::new();
        let mut b = Welford::new();
        for (i, x) in data.iter().enumerate() {
            all.push(*x);
            if i < 300 {
                a.push(*x);
            } else {
                b.push(*x);
            }
        }
        a.merge(&b);
        assert_eq!(a.n(), all.n());
        assert!(close(a.mean(), all.mean(), 1e-9));
        assert!(close(a.variance(), all.variance(), 1e-9));
        let mut empty = Welford::new();
        empty.merge(&all);
        assert_eq!(empty, all);
        let before = all.clone();
        all.merge(&Welford::new());
        assert_eq!(all, before);
    }

    #[test]
    fn p2_exact_below_five() {
        let mut q = P2Quantile::new(0.5);
        assert_eq!(q.value(), None);
        q.push(3.0);
        assert_eq!(q.value(), Some(3.0));
        q.push(1.0);
        q.push(2.0);
        assert_eq!(q.value(), Some(2.0));
        q.push(10.0);
        assert!(close(q.value().unwrap(), 2.5, 1e-12));
        assert_eq!(q.count(), 4);
    }

    fn exact(mut v: Vec<f64>, p: f64) -> f64 {
        v.sort_by(f64::total_cmp);
        interpolated_quantile(&v, p)
    }

    #[test]
    fn p2_close_to_exact_uniform() {
        for p in [0.05, 0.25, 0.5, 0.9, 0.95] {
            let mut rng = SplitMix64(42);
            let data: Vec<f64> = (0..20_000).map(|_| rng.unit() * 100.0).collect();
            let mut q = P2Quantile::new(p);
            for x in &data {
                q.push(*x);
            }
            let truth = exact(data, p);
            let est = q.value().unwrap();
            assert!(close(est, truth, 2.0), "p={p} est={est} truth={truth}");
        }
    }

    #[test]
    fn p2_close_to_exact_normal() {
        for p in [0.05, 0.5, 0.95] {
            let mut rng = SplitMix64(1234);
            let data: Vec<f64> = (0..10_000).map(|_| rng.normal()).collect();
            let mut q = P2Quantile::new(p);
            for x in &data {
                q.push(*x);
            }
            let truth = exact(data, p);
            let est = q.value().unwrap();
            // within a few percent of the spread (about 6.6 for N(0,1) at p01..p99)
            assert!(close(est, truth, 0.1), "p={p} est={est} truth={truth}");
        }
    }

    #[test]
    fn p2_sorted_input_stays_sane() {
        let mut q = P2Quantile::new(0.5);
        for i in 0..1001 {
            q.push(f64::from(i));
        }
        let v = q.value().unwrap();
        assert!(close(v, 500.0, 25.0), "{v}");
    }

    #[test]
    fn ewma_behaviour() {
        let mut e = Ewma::new(0.5);
        assert_eq!(e.value(), None);
        assert_eq!(e.push(10.0), 10.0);
        assert_eq!(e.push(20.0), 15.0);
        assert_eq!(e.push(f64::NAN), 15.0);
        assert_eq!(e.n, 2);
        let e2 = Ewma::new(5.0);
        assert_eq!(e2.alpha, 1.0);
    }

    #[test]
    fn baseline_scores() {
        let mut rng = SplitMix64(9);
        let mut b = FeatureBaseline::new();
        assert_eq!(b.zscore(1.0, 0), None);
        for _ in 0..5000 {
            b.push(rng.normal() * 2.0 + 50.0);
        }
        let z = b.zscore(56.0, 100).unwrap();
        assert!(close(z, 3.0, 0.2), "{z}");
        let rz = b.robust_z(56.0, 100).unwrap();
        assert!(close(rz, 3.0, 0.3), "{rz}");
        assert_eq!(b.zscore(56.0, 10_000), None);
        let s = b.summary();
        assert_eq!(s.n, 5000);
        assert!(close(s.mean, 50.0, 0.2));
        assert!(close(s.p50.unwrap(), 50.0, 0.2));
        assert!(s.p05.unwrap() < s.p50.unwrap() && s.p50.unwrap() < s.p95.unwrap());
    }

    #[test]
    fn baseline_constant_feature_gives_none() {
        let mut b = FeatureBaseline::new();
        for _ in 0..100 {
            b.push(1.0);
        }
        assert_eq!(b.zscore(2.0, 10), None);
        assert_eq!(b.robust_z(2.0, 10), None);
    }

    #[test]
    fn brackets() {
        assert_eq!(bracket_of(1499.0, 100.0), 14);
        assert_eq!(bracket_of(-50.0, 100.0), 0);
        assert_eq!(bracket_of(100.0, 0.0), 0);
        assert_eq!(bracket_of(f64::NAN, 100.0), 0);
        assert_eq!(bracket_of(1e300, 1.0), u32::MAX);
    }

    #[test]
    fn population_stats() {
        let mut ps = PopulationStats::new(50);
        let mut rng = SplitMix64(5);
        for _ in 0..200 {
            let mut m = BTreeMap::new();
            m.insert("accuracy".to_string(), 0.3 + rng.normal() * 0.05);
            m.insert("reaction_ms".to_string(), 250.0 + rng.normal() * 30.0);
            ps.observe_all(3, &m);
        }
        ps.observe(7, "accuracy", 0.5);
        assert_eq!(ps.bracket_count(), 2);
        assert!(ps.baseline(3, "accuracy").is_some());
        assert!(ps.baseline(3, "missing").is_none());
        let z = ps.zscore(3, "accuracy", 0.6).unwrap();
        assert!(z > 4.0, "{z}");
        assert_eq!(ps.zscore(7, "accuracy", 0.6), None);
        let mut q = BTreeMap::new();
        q.insert("accuracy".to_string(), 0.3);
        q.insert("reaction_ms".to_string(), 100.0);
        q.insert("unknown".to_string(), 1.0);
        let zs = ps.zscores(3, &q);
        assert_eq!(zs.len(), 2);
        assert!(zs["reaction_ms"] < -3.0);
        let json = serde_json::to_string(&ps).unwrap();
        let back: PopulationStats = serde_json::from_str(&json).unwrap();
        assert_eq!(back.bracket_count(), 2);
        let (a, b) = (
            back.baseline(3, "accuracy").unwrap().summary(),
            ps.baseline(3, "accuracy").unwrap().summary(),
        );
        assert_eq!(a.n, b.n);
        assert!(close(a.mean, b.mean, 1e-12));
        assert!(close(a.p95.unwrap(), b.p95.unwrap(), 1e-12));
    }

    #[test]
    fn account_history() {
        let mut h = AccountHistory::new(0.5);
        let mut m = BTreeMap::new();
        m.insert("kd".to_string(), 1.0);
        h.update(&m);
        m.insert("kd".to_string(), 3.0);
        m.insert("hs".to_string(), 0.2);
        h.update(&m);
        assert_eq!(h.matches, 2);
        assert_eq!(h.value("kd"), Some(2.0));
        assert_eq!(h.value("hs"), Some(0.2));
        assert_eq!(h.value("nope"), None);
        let snap = h.snapshot();
        assert_eq!(snap.keys().cloned().collect::<Vec<_>>(), vec!["hs", "kd"]);
    }
}
