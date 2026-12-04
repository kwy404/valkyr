//! Continuous learning: review verdicts become training labels, and drift
//! monitoring tells operators when the models no longer match the players.
//!
//! * [`labels_from_board`] turns closed community review cases into
//!   [`TrainingLabel`]s with a confidence that reflects how reliable the
//!   jury was (juror accuracy, trust weights, known answers). The
//!   [`LabelStore`] keeps one label per recording and player, preferring
//!   cases with a known answer, and exports the labels file read by
//!   `tools/valkyr-train` (`--labels`).
//! * [`DriftMonitor`] compares the current per bracket distribution of
//!   match features and model scores with the reference measured on the
//!   training data, using the population stability index (PSI) and the
//!   Kolmogorov Smirnov distance, and recommends a retrain when a feature
//!   moved too far.

use crate::engine::MatchReport;
use crate::event::PlayerId;
use crate::review::{Decision, ReviewBoard};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Class of a training label.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LabelClass {
    /// The player cheated in the recording.
    Cheat,
    /// The player played legitimately.
    Clean,
}

fn one() -> f64 {
    1.0
}

/// One labelled player in one recording (the trainer's labels file is a
/// JSON array of these).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrainingLabel {
    /// Recording file or reference (a review case's `evidence_ref`).
    pub recording: String,
    /// Player in the recording.
    pub player: PlayerId,
    /// Label.
    pub label: LabelClass,
    /// Probability that the label is right, 0.5 to 1; used as the sample
    /// weight when training.
    #[serde(default = "one")]
    pub confidence: f64,
    /// The case had a known answer.
    #[serde(default)]
    pub gold: bool,
    /// Review case the label came from.
    #[serde(default)]
    pub case: Option<u64>,
}

/// How review outcomes become labels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LabelPolicy {
    /// Labels below this confidence are dropped.
    pub min_confidence: f64,
    /// Juror accuracies are clamped to `[0.5, max_juror_accuracy]` so one
    /// juror never makes a label certain.
    pub max_juror_accuracy: f64,
}

impl Default for LabelPolicy {
    fn default() -> Self {
        LabelPolicy {
            min_confidence: 0.8,
            max_juror_accuracy: 0.95,
        }
    }
}

/// Labels from every closed case of a review board. Gold cases use their
/// known answer with confidence 1. Decided cases use the verdict, with a
/// confidence from a naive Bayes combination of the decisive votes: each
/// juror adds `trust weight * ln(acc / (1 - acc))` log odds for their side.
/// Inconclusive cases give no label.
pub fn labels_from_board(board: &ReviewBoard, policy: &LabelPolicy) -> Vec<TrainingLabel> {
    let mut out = Vec::new();
    for case in board.cases.values() {
        let Some(outcome) = case.outcome.as_ref() else {
            continue;
        };
        let (label, confidence) = if let Some(g) = case.gold {
            (
                if g {
                    LabelClass::Cheat
                } else {
                    LabelClass::Clean
                },
                1.0,
            )
        } else {
            let label = match outcome.decision {
                Decision::Guilty => LabelClass::Cheat,
                Decision::NotGuilty => LabelClass::Clean,
                Decision::Inconclusive => continue,
            };
            let mut lo = 0.0;
            for v in &case.votes {
                let Some(j) = board.jurors.get(&v.juror) else {
                    continue;
                };
                let acc = j.accuracy().clamp(0.5, policy.max_juror_accuracy.max(0.5));
                let llr = j.weight * (acc / (1.0 - acc)).ln();
                match v.choice {
                    crate::review::Choice::Cheating => lo += llr,
                    crate::review::Choice::Clean => lo -= llr,
                    crate::review::Choice::Unsure => {}
                }
            }
            if label == LabelClass::Clean {
                lo = -lo;
            }
            (label, 1.0 / (1.0 + (-lo).exp()))
        };
        if confidence < policy.min_confidence {
            continue;
        }
        out.push(TrainingLabel {
            recording: case.evidence_ref.clone(),
            player: case.suspect,
            label,
            confidence,
            gold: case.gold.is_some(),
            case: Some(case.id),
        });
    }
    out
}

/// Training labels, one per recording and player.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LabelStore {
    /// Labels sorted by recording then player.
    pub labels: Vec<TrainingLabel>,
}

impl LabelStore {
    /// Adds a label. An existing label for the same recording and player
    /// is replaced when the new one is gold and the old one is not, or
    /// both have the same gold status and the new one is more confident.
    pub fn add(&mut self, l: TrainingLabel) {
        let key = |x: &TrainingLabel| (x.recording.clone(), x.player);
        match self.labels.binary_search_by(|x| key(x).cmp(&key(&l))) {
            Ok(i) => {
                let old = &self.labels[i];
                if (l.gold && !old.gold) || (l.gold == old.gold && l.confidence > old.confidence) {
                    self.labels[i] = l;
                }
            }
            Err(i) => self.labels.insert(i, l),
        }
    }

    /// Adds every label of a review board.
    pub fn ingest_board(&mut self, board: &ReviewBoard, policy: &LabelPolicy) {
        for l in labels_from_board(board, policy) {
            self.add(l);
        }
    }

    /// The labels file read by the trainer (a JSON array).
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&self.labels).expect("labels serialize")
    }

    /// Parses a labels file.
    ///
    /// # Errors
    /// The JSON error.
    pub fn from_json(s: &str) -> Result<LabelStore, serde_json::Error> {
        let mut st = LabelStore::default();
        for l in serde_json::from_str::<Vec<TrainingLabel>>(s)? {
            st.add(l);
        }
        Ok(st)
    }

    /// Counts per class.
    pub fn counts(&self) -> (usize, usize) {
        let cheat = self
            .labels
            .iter()
            .filter(|l| l.label == LabelClass::Cheat)
            .count();
        (cheat, self.labels.len() - cheat)
    }
}

/// Reference distribution of one feature.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeatureReference {
    /// Samples behind the reference.
    pub n: u64,
    /// Inner bin edges (reference quantiles) for the PSI.
    pub edges: Vec<f64>,
    /// Share of reference samples per bin (`edges.len() + 1` bins).
    pub shares: Vec<f64>,
    /// Reference quantiles at `k / (len - 1)`, for the KS distance.
    pub quantiles: Vec<f64>,
}

fn quantile_sorted(s: &[f64], q: f64) -> f64 {
    let pos = q.clamp(0.0, 1.0) * (s.len() - 1) as f64;
    let (i, f) = (pos.floor() as usize, pos - pos.floor());
    if i + 1 < s.len() {
        s[i] + f * (s[i + 1] - s[i])
    } else {
        s[i]
    }
}

fn bin_of(edges: &[f64], x: f64) -> usize {
    edges.partition_point(|e| *e < x)
}

impl FeatureReference {
    /// Builds a reference with `bins` quantile bins and `points` KS points.
    /// `None` for fewer than 2 finite samples.
    pub fn from_samples(values: &[f64], bins: usize, points: usize) -> Option<FeatureReference> {
        let mut s: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
        if s.len() < 2 {
            return None;
        }
        s.sort_by(f64::total_cmp);
        let bins = bins.max(2);
        let mut edges: Vec<f64> = (1..bins)
            .map(|k| quantile_sorted(&s, k as f64 / bins as f64))
            .collect();
        edges.dedup();
        let mut shares = vec![0.0; edges.len() + 1];
        for v in &s {
            shares[bin_of(&edges, *v)] += 1.0;
        }
        shares.iter_mut().for_each(|x| *x /= s.len() as f64);
        let points = points.max(2);
        let quantiles = (0..points)
            .map(|k| quantile_sorted(&s, k as f64 / (points - 1) as f64))
            .collect();
        Some(FeatureReference {
            n: s.len() as u64,
            edges,
            shares,
            quantiles,
        })
    }

    /// Population stability index of `values` against the reference.
    pub fn psi(&self, values: &[f64]) -> f64 {
        let vals: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
        if vals.is_empty() {
            return 0.0;
        }
        let mut cur = vec![0.0; self.shares.len()];
        for v in &vals {
            cur[bin_of(&self.edges, *v)] += 1.0;
        }
        let eps = 1e-4;
        cur.iter()
            .zip(&self.shares)
            .map(|(c, r)| {
                let c = (c / vals.len() as f64).max(eps);
                let r = r.max(eps);
                (c - r) * (c / r).ln()
            })
            .sum()
    }

    /// Kolmogorov Smirnov distance between `values` and the reference,
    /// evaluated at the reference quantiles.
    pub fn ks(&self, values: &[f64]) -> f64 {
        let mut s: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
        if s.is_empty() || self.quantiles.len() < 2 {
            return 0.0;
        }
        s.sort_by(f64::total_cmp);
        let m = (self.quantiles.len() - 1) as f64;
        let n = s.len() as f64;
        let mut d: f64 = 0.0;
        for (k, q) in self.quantiles.iter().enumerate() {
            let below = s.partition_point(|v| *v < *q) as f64 / n;
            let at = s.partition_point(|v| *v <= *q) as f64 / n;
            let f = k as f64 / m;
            d = d.max((below - f).abs()).max((at - f).abs());
        }
        d
    }
}

/// Reference distributions per skill bracket and feature.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DriftReference {
    /// What the reference was measured on.
    #[serde(default)]
    pub source: String,
    /// Bracket, then feature.
    pub brackets: BTreeMap<u32, BTreeMap<String, FeatureReference>>,
}

impl DriftReference {
    /// Builds a reference from samples per bracket and feature.
    pub fn from_samples(
        source: &str,
        samples: &BTreeMap<u32, BTreeMap<String, Vec<f64>>>,
        bins: usize,
        points: usize,
    ) -> DriftReference {
        let brackets = samples
            .iter()
            .map(|(b, feats)| {
                let m = feats
                    .iter()
                    .filter_map(|(k, v)| {
                        Some((k.clone(), FeatureReference::from_samples(v, bins, points)?))
                    })
                    .collect();
                (*b, m)
            })
            .collect();
        DriftReference {
            source: source.into(),
            brackets,
        }
    }

    /// Parses a reference.
    ///
    /// # Errors
    /// The JSON error.
    pub fn from_json(s: &str) -> Result<DriftReference, serde_json::Error> {
        serde_json::from_str(s)
    }
}

/// The reference shipped with the bundled models: honest players of the
/// training corpus (`models/drift-reference.json`). `None` if the bundled
/// file does not parse.
pub fn default_reference() -> Option<DriftReference> {
    DriftReference::from_json(include_str!("../models/drift-reference.json"))
        .ok()
        .filter(|r| !r.brackets.is_empty())
}

/// Drift thresholds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DriftConfig {
    /// PSI at which a feature is reported as moving.
    pub psi_warn: f64,
    /// PSI at which a feature has drifted.
    pub psi_alert: f64,
    /// KS distance at which a feature has drifted.
    pub ks_alert: f64,
    /// Current samples needed before a feature is judged.
    pub min_samples: usize,
    /// Current samples kept per bracket and feature (oldest dropped).
    pub window: usize,
}

impl Default for DriftConfig {
    fn default() -> Self {
        DriftConfig {
            psi_warn: 0.1,
            psi_alert: 0.25,
            ks_alert: 0.2,
            min_samples: 100,
            window: 5000,
        }
    }
}

/// Drift status of one feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriftStatus {
    /// Too few current samples.
    Insufficient,
    /// Within the thresholds.
    Ok,
    /// PSI above the warning level.
    Warn,
    /// PSI or KS above the alert level.
    Alert,
}

/// Drift of one feature in one bracket.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeatureDrift {
    /// Bracket.
    pub bracket: u32,
    /// Feature.
    pub feature: String,
    /// Current samples.
    pub n: usize,
    /// Reference samples.
    pub n_reference: u64,
    /// Population stability index.
    pub psi: f64,
    /// Kolmogorov Smirnov distance.
    pub ks: f64,
    /// Verdict.
    pub status: DriftStatus,
}

/// Result of a drift check.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DriftReport {
    /// One row per bracket and feature with a reference, worst first.
    pub features: Vec<FeatureDrift>,
    /// Some feature is in `Alert`.
    pub retrain_recommended: bool,
    /// One line summary.
    pub summary: String,
}

/// Collects current samples and compares them with a reference.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DriftMonitor {
    /// Thresholds.
    pub config: DriftConfig,
    /// Reference.
    pub reference: DriftReference,
    /// Current samples per bracket and feature.
    pub current: BTreeMap<u32, BTreeMap<String, VecDeque<f64>>>,
}

impl DriftMonitor {
    /// New monitor.
    pub fn new(reference: DriftReference, config: DriftConfig) -> Self {
        DriftMonitor {
            config,
            reference,
            current: BTreeMap::new(),
        }
    }

    /// Adds one value.
    pub fn observe(&mut self, bracket: u32, feature: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        let cap = self.config.window.max(1);
        let q = self
            .current
            .entry(bracket)
            .or_default()
            .entry(feature.to_string())
            .or_default();
        q.push_back(value);
        while q.len() > cap {
            q.pop_front();
        }
    }

    /// Adds the features and the sequence model aggregate of a match
    /// report (as `seq_max_aggregate`). Feed it players that were not
    /// flagged, so the comparison is with the honest reference.
    pub fn observe_report(&mut self, r: &MatchReport) {
        for (k, v) in &r.features {
            self.observe(r.bracket, k, *v);
        }
        if let Some(a) = r.seq.max_aggregate {
            self.observe(r.bracket, "seq_max_aggregate", a);
        }
    }

    /// Compares every feature that has a reference.
    pub fn report(&self) -> DriftReport {
        let c = &self.config;
        let mut rows = Vec::new();
        for (b, feats) in &self.reference.brackets {
            for (k, refd) in feats {
                let cur: Vec<f64> = self
                    .current
                    .get(b)
                    .and_then(|m| m.get(k))
                    .map(|q| q.iter().copied().collect())
                    .unwrap_or_default();
                let (psi, ks) = if cur.is_empty() {
                    (0.0, 0.0)
                } else {
                    (refd.psi(&cur), refd.ks(&cur))
                };
                let status = if cur.len() < c.min_samples {
                    DriftStatus::Insufficient
                } else if psi >= c.psi_alert || ks >= c.ks_alert {
                    DriftStatus::Alert
                } else if psi >= c.psi_warn {
                    DriftStatus::Warn
                } else {
                    DriftStatus::Ok
                };
                rows.push(FeatureDrift {
                    bracket: *b,
                    feature: k.clone(),
                    n: cur.len(),
                    n_reference: refd.n,
                    psi,
                    ks,
                    status,
                });
            }
        }
        rows.sort_by(|a, b| {
            b.status
                .cmp(&a.status)
                .then_with(|| b.psi.total_cmp(&a.psi))
                .then_with(|| a.bracket.cmp(&b.bracket))
                .then_with(|| a.feature.cmp(&b.feature))
        });
        let alerts = rows
            .iter()
            .filter(|r| r.status == DriftStatus::Alert)
            .count();
        let warns = rows
            .iter()
            .filter(|r| r.status == DriftStatus::Warn)
            .count();
        let judged = rows
            .iter()
            .filter(|r| r.status != DriftStatus::Insufficient)
            .count();
        let summary = if alerts > 0 {
            format!(
                "{} of {} judged features drifted (worst: {} in bracket {}, PSI {:.2}); retrain recommended",
                alerts, judged, rows[0].feature, rows[0].bracket, rows[0].psi
            )
        } else {
            format!("{} judged features, {} moving, none drifted", judged, warns)
        };
        DriftReport {
            retrain_recommended: alerts > 0,
            features: rows,
            summary,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::review::{Choice, ReviewConfig};

    #[test]
    fn review_cases_become_weighted_labels() {
        let mut b = ReviewBoard::new(ReviewConfig {
            jurors_per_case: 5,
            min_votes: 3,
            ..ReviewConfig::default()
        });
        for j in 1..=5 {
            b.add_juror(j, 1.0);
        }
        // Give jurors a track record: four gold cases they all get right.
        for g in 0..4 {
            let c = b.open_case(100 + g, "gold.json", 0, Some(true));
            for j in b.assign(c, &[], 9).unwrap() {
                b.vote(c, j, Choice::Cheating, 1).unwrap();
            }
            b.close(c, 2).unwrap();
        }
        let guilty = b.open_case(7, "m1.json", 10, None);
        for j in b.assign(guilty, &[], 9).unwrap() {
            b.vote(guilty, j, Choice::Cheating, 11).unwrap();
        }
        b.close(guilty, 12).unwrap();
        let split = b.open_case(8, "m1.json", 10, None);
        let js = b.assign(split, &[], 9).unwrap();
        for (k, j) in js.iter().enumerate() {
            let ch = if k % 2 == 0 {
                Choice::Cheating
            } else {
                Choice::Clean
            };
            b.vote(split, *j, ch, 11).unwrap();
        }
        b.close(split, 12).unwrap();
        let labels = labels_from_board(&b, &LabelPolicy::default());
        let l7 = labels.iter().find(|l| l.player == 7).expect("guilty label");
        assert_eq!(l7.label, LabelClass::Cheat);
        assert!(l7.confidence > 0.95 && !l7.gold);
        assert!(labels.iter().all(|l| l.player != 8), "inconclusive dropped");
        let gold = labels.iter().filter(|l| l.gold).count();
        assert_eq!(gold, 4);
        let mut store = LabelStore::default();
        store.ingest_board(&b, &LabelPolicy::default());
        // The four gold cases share a recording but not a player.
        assert_eq!(store.labels.len(), 5);
        store.add(TrainingLabel {
            recording: "m1.json".into(),
            player: 7,
            label: LabelClass::Clean,
            confidence: 1.0,
            gold: true,
            case: None,
        });
        let back = LabelStore::from_json(&store.to_json()).unwrap();
        assert_eq!(back, store);
        let l = back.labels.iter().find(|l| l.player == 7).unwrap();
        assert_eq!(l.label, LabelClass::Clean, "gold replaces a jury label");
        assert_eq!(back.counts(), (4, 1));
        // Minimal labels file form.
        let min = LabelStore::from_json(r#"[{"recording":"a.json","player":3,"label":"cheat"}]"#)
            .unwrap();
        assert_eq!(min.labels[0].confidence, 1.0);
    }

    fn sample(seed: u64, n: usize, shift: f64) -> Vec<f64> {
        let mut s = seed;
        (0..n)
            .map(|_| {
                s = s
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                ((s >> 11) as f64 / (1u64 << 53) as f64) + shift
            })
            .collect()
    }

    #[test]
    fn drift_is_detected_and_stable_data_passes() {
        let mut ref_samples: BTreeMap<u32, BTreeMap<String, Vec<f64>>> = BTreeMap::new();
        ref_samples
            .entry(2)
            .or_default()
            .insert("reaction_ms".into(), sample(1, 2000, 0.0));
        let r = DriftReference::from_samples("test", &ref_samples, 10, 21);
        let fr = &r.brackets[&2]["reaction_ms"];
        assert_eq!(fr.shares.len(), 10);
        assert!(fr.psi(&sample(2, 2000, 0.0)) < 0.02);
        assert!(fr.ks(&sample(2, 2000, 0.0)) < 0.05);
        assert!(fr.psi(&sample(3, 2000, 0.3)) > 0.25);
        let mut m = DriftMonitor::new(r.clone(), DriftConfig::default());
        for v in sample(4, 50, 0.0) {
            m.observe(2, "reaction_ms", v);
        }
        assert_eq!(m.report().features[0].status, DriftStatus::Insufficient);
        for v in sample(5, 500, 0.0) {
            m.observe(2, "reaction_ms", v);
        }
        let rep = m.report();
        assert_eq!(rep.features[0].status, DriftStatus::Ok, "{:?}", rep);
        assert!(!rep.retrain_recommended);
        let mut m = DriftMonitor::new(r, DriftConfig::default());
        for v in sample(6, 500, 0.4) {
            m.observe(2, "reaction_ms", v);
        }
        let rep = m.report();
        assert_eq!(rep.features[0].status, DriftStatus::Alert);
        assert!(rep.retrain_recommended && rep.summary.contains("retrain"));
        let json = serde_json::to_string(&m.reference).unwrap();
        let back = DriftReference::from_json(&json).unwrap();
        let (a, b) = (
            &back.brackets[&2]["reaction_ms"],
            &m.reference.brackets[&2]["reaction_ms"],
        );
        assert_eq!(a.n, b.n);
        assert!(a
            .edges
            .iter()
            .zip(&b.edges)
            .all(|(x, y)| (x - y).abs() < 1e-12));
    }
}
