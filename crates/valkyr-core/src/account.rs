//! Opt in account level signals.
//!
//! Everything here is opt in: it only runs on data the game chooses to
//! supply. Nothing is collected from the player's machine by this module.
//!
//! * [`AccountLinker`] links accounts that share an identifier the game
//!   supplies (device token, payment token, ...) while storing only salted
//!   hashes of those identifiers.
//! * [`SmurfDetector`] flags young accounts that perform far above their
//!   bracket or climb the rating ladder abnormally fast.
//! * [`AltDetector`] finds accounts whose play style profile is very close
//!   to another account's (possible alternate accounts).
//!
//! These are signals for review, not proof: shared devices (families,
//! internet cafes) and genuinely talented new players are expected.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// Another account sharing at least one identifier with a given account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkedAccount {
    /// The other account id.
    pub other: u64,
    /// Kinds of identifiers shared (sorted, deduplicated).
    pub shared_kinds: Vec<String>,
}

/// Links accounts through shared identifiers without storing them.
///
/// Games should pass identifiers that are already hashed or tokenized on
/// their side (for example a device token or a payment processor token),
/// never raw hardware serials or card numbers. The linker then hashes them
/// again as `sha256(salt || kind || 0x00 || token)`, so the stored state
/// cannot be joined with another deployment. The salt must be random and
/// kept secret per deployment; note that it is part of the serialized
/// state, so persisted linker state must be protected like the salt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccountLinker {
    /// Secret per deployment salt.
    pub salt: [u8; 32],
    /// Accounts by salted token hash (lower case hex).
    pub tokens: BTreeMap<String, BTreeSet<u64>>,
    /// `(kind, hash)` pairs by account.
    pub by_account: BTreeMap<u64, BTreeSet<(String, String)>>,
    /// Last time (caller clock, ms) each account presented a token, for
    /// retention limits. Accounts without an entry are never pruned.
    #[serde(default)]
    pub last_seen: BTreeMap<u64, u64>,
}

impl AccountLinker {
    /// Creates an empty linker with the deployment salt.
    #[must_use]
    pub fn new(salt: [u8; 32]) -> Self {
        Self {
            salt,
            tokens: BTreeMap::new(),
            by_account: BTreeMap::new(),
            last_seen: BTreeMap::new(),
        }
    }

    /// Salted hash of a token, as lower case hex.
    #[must_use]
    pub fn hash_token(&self, kind: &str, token: &str) -> String {
        let mut h = Sha256::new();
        h.update(self.salt);
        h.update(kind.as_bytes());
        h.update([0u8]);
        h.update(token.as_bytes());
        let digest = h.finalize();
        let mut out = String::with_capacity(64);
        for b in digest {
            let _ = write!(out, "{b:02x}");
        }
        out
    }

    /// Records that `account` presented `token` of the given `kind`. Only
    /// the salted hash is stored. Empty tokens are ignored.
    pub fn add_token(&mut self, account: u64, kind: &str, token: &str) {
        if token.is_empty() {
            return;
        }
        let hash = self.hash_token(kind, token);
        self.tokens.entry(hash.clone()).or_default().insert(account);
        self.by_account
            .entry(account)
            .or_default()
            .insert((kind.to_string(), hash));
    }

    /// Like [`AccountLinker::add_token`], and records `now_ms` as the last
    /// time the account was seen (see [`AccountLinker::prune`]).
    pub fn add_token_at(&mut self, account: u64, kind: &str, token: &str, now_ms: u64) {
        if token.is_empty() {
            return;
        }
        self.add_token(account, kind, token);
        let t = self.last_seen.entry(account).or_insert(now_ms);
        *t = (*t).max(now_ms);
    }

    /// Retention limit: forgets every account last seen more than
    /// `retention_ms` before `now_ms`. Returns the forgotten accounts.
    pub fn prune(&mut self, now_ms: u64, retention_ms: u64) -> Vec<u64> {
        let old: Vec<u64> = self
            .last_seen
            .iter()
            .filter(|(_, t)| now_ms.saturating_sub(**t) > retention_ms)
            .map(|(a, _)| *a)
            .collect();
        for a in &old {
            self.remove_account(*a);
        }
        old
    }

    /// Number of accounts with at least one token.
    pub fn accounts(&self) -> usize {
        self.by_account.len()
    }

    /// Forgets everything about an account (for deletion requests).
    pub fn remove_account(&mut self, account: u64) {
        self.last_seen.remove(&account);
        if let Some(pairs) = self.by_account.remove(&account) {
            for (_, hash) in pairs {
                if let Some(set) = self.tokens.get_mut(&hash) {
                    set.remove(&account);
                    if set.is_empty() {
                        self.tokens.remove(&hash);
                    }
                }
            }
        }
    }

    /// Accounts sharing at least one identifier with `account`, sorted by
    /// id.
    #[must_use]
    pub fn linked(&self, account: u64) -> Vec<LinkedAccount> {
        let mut found: BTreeMap<u64, BTreeSet<String>> = BTreeMap::new();
        if let Some(pairs) = self.by_account.get(&account) {
            for (kind, hash) in pairs {
                if let Some(accounts) = self.tokens.get(hash) {
                    for other in accounts.iter().filter(|o| **o != account) {
                        found.entry(*other).or_default().insert(kind.clone());
                    }
                }
            }
        }
        found
            .into_iter()
            .map(|(other, kinds)| LinkedAccount {
                other,
                shared_kinds: kinds.into_iter().collect(),
            })
            .collect()
    }
}

/// Settings for [`SmurfDetector`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmurfConfig {
    /// Accounts with at most this many matches are considered new.
    pub new_account_matches: u32,
    /// Mean performance z score (against the bracket) that flags a smurf.
    pub z_threshold: f64,
    /// Observations needed before any signal.
    pub min_matches: u32,
    /// Rating gained per match that is considered abnormal.
    pub rating_gain_per_match: f64,
}

impl Default for SmurfConfig {
    fn default() -> Self {
        Self {
            new_account_matches: 30,
            z_threshold: 2.0,
            min_matches: 5,
            rating_gain_per_match: 25.0,
        }
    }
}

/// Per account running state of the smurf detector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmurfState {
    /// Matches played at the first observation.
    pub first_matches: u32,
    /// Rating at the first observation.
    pub first_rating: f64,
    /// Matches played at the latest observation.
    pub last_matches: u32,
    /// Rating at the latest observation.
    pub last_rating: f64,
    /// Sum of observed performance z scores.
    pub z_sum: f64,
    /// Number of observations.
    pub observations: u32,
}

/// A smurf signal for review.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmurfSignal {
    /// Account id.
    pub account: u64,
    /// Strength in [0, 1]; at least 0.5 whenever a threshold is crossed.
    pub score: f64,
    /// Mean performance z score over the observations.
    pub mean_z: f64,
    /// Matches played.
    pub matches: u32,
    /// Rating gained per match since the first observation.
    pub rating_gain_per_match: f64,
    /// Plain text explanation.
    pub explanation: String,
}

/// Flags young accounts that outperform their bracket or climb too fast.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SmurfDetector {
    /// Settings.
    pub config: SmurfConfig,
    /// State by account.
    pub accounts: BTreeMap<u64, SmurfState>,
}

impl SmurfDetector {
    /// Creates a detector.
    #[must_use]
    pub fn new(config: SmurfConfig) -> Self {
        Self {
            config,
            accounts: BTreeMap::new(),
        }
    }

    /// Feeds one match result: total matches played by the account, its
    /// rating after the match, and its performance z score against its
    /// bracket. Returns a signal when the account is still new, has at
    /// least `min_matches` observations, and its mean z or its rating gain
    /// per match crosses the configured thresholds. Non finite inputs are
    /// ignored.
    pub fn observe(
        &mut self,
        account: u64,
        matches_played: u32,
        rating: f64,
        performance_z: f64,
    ) -> Option<SmurfSignal> {
        if !rating.is_finite() || !performance_z.is_finite() {
            return None;
        }
        let st = self.accounts.entry(account).or_insert(SmurfState {
            first_matches: matches_played,
            first_rating: rating,
            last_matches: matches_played,
            last_rating: rating,
            z_sum: 0.0,
            observations: 0,
        });
        st.last_matches = matches_played;
        st.last_rating = rating;
        st.z_sum += performance_z;
        st.observations = st.observations.saturating_add(1);
        let cfg = &self.config;
        if matches_played > cfg.new_account_matches || st.observations < cfg.min_matches.max(1) {
            return None;
        }
        let mean_z = st.z_sum / f64::from(st.observations);
        let span = matches_played.saturating_sub(st.first_matches);
        let gain = if span > 0 {
            (rating - st.first_rating) / f64::from(span)
        } else {
            0.0
        };
        let z_hit = mean_z >= cfg.z_threshold;
        let gain_hit = cfg.rating_gain_per_match > 0.0 && gain >= cfg.rating_gain_per_match;
        if !z_hit && !gain_hit {
            return None;
        }
        let z_part = if cfg.z_threshold > 0.0 {
            (mean_z / (2.0 * cfg.z_threshold)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let gain_part = if cfg.rating_gain_per_match > 0.0 {
            (gain / (2.0 * cfg.rating_gain_per_match)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut score = 1.0 - (1.0 - z_part) * (1.0 - gain_part);
        if score < 0.5 {
            score = 0.5;
        }
        let mut reasons = Vec::new();
        if z_hit {
            reasons.push(format!(
                "mean performance z {:.2} over {} matches is above {:.2}",
                mean_z, st.observations, cfg.z_threshold
            ));
        }
        if gain_hit {
            reasons.push(format!(
                "rating gain {:.1} per match is above {:.1}",
                gain, cfg.rating_gain_per_match
            ));
        }
        Some(SmurfSignal {
            account,
            score,
            mean_z,
            matches: matches_played,
            rating_gain_per_match: gain,
            explanation: format!(
                "new account ({} matches): {}",
                matches_played,
                reasons.join("; ")
            ),
        })
    }
}

/// Finds accounts with near identical play style profiles.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AltDetector {
    /// Profiles with fewer matches are ignored when comparing.
    pub min_matches: u32,
    /// `(matches, features)` by account.
    pub profiles: BTreeMap<u64, (u32, BTreeMap<String, f64>)>,
}

impl AltDetector {
    /// Creates a detector that ignores profiles with fewer than
    /// `min_matches` matches.
    #[must_use]
    pub fn new(min_matches: u32) -> Self {
        Self {
            min_matches,
            profiles: BTreeMap::new(),
        }
    }

    /// Stores or replaces an account profile (for example the snapshot of
    /// a smoothed feature history). Non finite features are dropped.
    pub fn update(&mut self, account: u64, matches: u32, features: &BTreeMap<String, f64>) {
        let clean: BTreeMap<String, f64> = features
            .iter()
            .filter(|(_, v)| v.is_finite())
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        self.profiles.insert(account, (matches, clean));
    }

    /// Per feature mean and population standard deviation across all
    /// stored profiles.
    fn feature_stats(&self) -> BTreeMap<&str, (f64, f64)> {
        let mut acc: BTreeMap<&str, (f64, f64, f64)> = BTreeMap::new();
        for (_, feats) in self.profiles.values() {
            for (k, v) in feats {
                let e = acc.entry(k.as_str()).or_insert((0.0, 0.0, 0.0));
                e.0 += 1.0;
                e.1 += v;
                e.2 += v * v;
            }
        }
        acc.into_iter()
            .map(|(k, (n, s, s2))| {
                let m = s / n;
                let var = (s2 / n - m * m).max(0.0);
                (k, (m, var.sqrt()))
            })
            .collect()
    }

    /// Accounts whose profile has cosine similarity at least `min_cosine`
    /// with `account`, sorted by similarity descending (ties by id).
    /// Features are z standardized across all stored profiles; only
    /// features present in both profiles and varying in the population are
    /// compared, and at least two such features are required. The account
    /// itself and profiles with too few matches are excluded (an empty list
    /// is returned when `account` itself has too few matches).
    #[must_use]
    pub fn similar(&self, account: u64, min_cosine: f64) -> Vec<(u64, f64)> {
        let Some((m, mine)) = self.profiles.get(&account) else {
            return Vec::new();
        };
        if *m < self.min_matches {
            return Vec::new();
        }
        let stats = self.feature_stats();
        let z = |k: &str, v: f64| -> Option<f64> {
            let (mean, sd) = stats.get(k)?;
            if *sd > 1e-12 {
                Some((v - mean) / sd)
            } else {
                None
            }
        };
        let mut out = Vec::new();
        for (other, (om, theirs)) in &self.profiles {
            if *other == account || *om < self.min_matches {
                continue;
            }
            let (mut dot, mut na, mut nb, mut used) = (0.0, 0.0, 0.0, 0u32);
            for (k, va) in mine {
                let Some(vb) = theirs.get(k) else { continue };
                let (Some(za), Some(zb)) = (z(k, *va), z(k, *vb)) else {
                    continue;
                };
                dot += za * zb;
                na += za * za;
                nb += zb * zb;
                used += 1;
            }
            if used < 2 || na <= 0.0 || nb <= 0.0 {
                continue;
            }
            let cos = dot / (na.sqrt() * nb.sqrt());
            if cos >= min_cosine {
                out.push((*other, cos));
            }
        }
        out.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linker_retention() {
        let mut l = AccountLinker::new([7u8; 32]);
        l.add_token_at(1, "device", "d1", 1_000);
        l.add_token_at(2, "device", "d1", 5_000);
        l.add_token(3, "device", "d1");
        assert_eq!(l.linked(3).len(), 2);
        assert_eq!(l.prune(10_000, 6_000), vec![1]);
        assert_eq!(l.accounts(), 2);
        assert_eq!(l.linked(3).len(), 1);
        assert!(l.prune(10_000, 6_000).is_empty());
        let json = serde_json::to_string(&l).unwrap();
        let back: AccountLinker = serde_json::from_str(&json).unwrap();
        assert_eq!(back, l);
    }

    #[test]
    fn linker_hashes_and_links() {
        let mut l = AccountLinker::new([7u8; 32]);
        l.add_token(1, "device", "dev-abc");
        l.add_token(2, "device", "dev-abc");
        l.add_token(2, "payment", "pay-xyz");
        l.add_token(3, "payment", "pay-xyz");
        l.add_token(1, "payment", "pay-xyz");
        l.add_token(4, "device", "other");
        l.add_token(5, "device", "");
        // same token string under another kind does not link
        l.add_token(6, "payment", "dev-abc");
        let json = serde_json::to_string(&l).unwrap();
        assert!(!json.contains("dev-abc") && !json.contains("pay-xyz"));
        assert_eq!(
            l.linked(1),
            vec![
                LinkedAccount {
                    other: 2,
                    shared_kinds: vec!["device".into(), "payment".into()]
                },
                LinkedAccount {
                    other: 3,
                    shared_kinds: vec!["payment".into()]
                },
            ]
        );
        assert!(l.linked(4).is_empty());
        assert!(l.linked(5).is_empty());
        assert!(l.linked(6).is_empty());
        assert!(l.linked(404).is_empty());
        let h = l.hash_token("device", "dev-abc");
        assert_eq!(h.len(), 64);
        assert!(h.bytes().all(|b| b.is_ascii_hexdigit()));
        let other_salt = AccountLinker::new([8u8; 32]);
        assert_ne!(other_salt.hash_token("device", "dev-abc"), h);
        l.remove_account(2);
        assert_eq!(l.linked(1).len(), 1);
        let back: AccountLinker = serde_json::from_str(&json).unwrap();
        assert_eq!(back.linked(1).len(), 2);
    }

    #[test]
    fn hash_is_stable() {
        // Deterministic, and the 0x00 separator keeps kind and token apart.
        let l = AccountLinker::new([0u8; 32]);
        let a = l.hash_token("k", "t");
        assert_eq!(a, l.hash_token("k", "t"));
        assert_ne!(a, l.hash_token("kt", ""));
    }

    #[test]
    fn smurf_high_performance() {
        let mut d = SmurfDetector::default();
        let mut last = None;
        for m in 1..=6u32 {
            last = d.observe(1, m, 1000.0, 3.0);
            if m < 5 {
                assert!(last.is_none());
            }
        }
        let s = last.unwrap();
        assert_eq!(s.account, 1);
        assert!((s.mean_z - 3.0).abs() < 1e-12);
        assert!(s.score >= 0.5 && s.score <= 1.0);
        assert!(s.explanation.contains("mean performance z"));
        assert!(s.explanation.is_ascii());
    }

    #[test]
    fn smurf_fast_climb() {
        let mut d = SmurfDetector::default();
        let mut last = None;
        for m in 1..=8u32 {
            last = d.observe(2, m, 1000.0 + 40.0 * f64::from(m), 0.5);
        }
        let s = last.unwrap();
        assert!((s.rating_gain_per_match - 40.0).abs() < 1e-9);
        assert!(s.explanation.contains("rating gain"));
    }

    #[test]
    fn smurf_quiet_cases() {
        let mut d = SmurfDetector::default();
        for m in 1..=20u32 {
            assert!(d.observe(3, m, 1000.0 + f64::from(m), 0.2).is_none());
        }
        // veteran accounts never fire
        for m in 100..120u32 {
            assert!(d.observe(4, m, 1000.0, 5.0).is_none());
        }
        assert!(d.observe(5, 1, f64::NAN, 1.0).is_none());
        let stronger = {
            let mut a = SmurfDetector::default();
            let mut b = SmurfDetector::default();
            let mut sa = None;
            let mut sb = None;
            for m in 1..=6u32 {
                sa = a.observe(1, m, 1000.0, 2.5);
                sb = b.observe(1, m, 1000.0, 4.0);
            }
            sb.unwrap().score > sa.unwrap().score
        };
        assert!(stronger);
    }

    fn profile(aim: f64, react: f64, strafe: f64) -> BTreeMap<String, f64> {
        let mut m = BTreeMap::new();
        m.insert("aim".to_string(), aim);
        m.insert("react".to_string(), react);
        m.insert("strafe".to_string(), strafe);
        m
    }

    #[test]
    fn alt_detector_finds_twin() {
        let mut a = AltDetector::new(10);
        a.update(1, 50, &profile(0.9, 150.0, 0.2));
        a.update(2, 40, &profile(0.88, 152.0, 0.21));
        a.update(3, 60, &profile(0.3, 260.0, 0.7));
        a.update(4, 45, &profile(0.5, 210.0, 0.5));
        a.update(5, 3, &profile(0.9, 150.0, 0.2)); // too few matches
        let s = a.similar(1, 0.9);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].0, 2);
        assert!(s[0].1 > 0.99);
        let all = a.similar(1, -1.0);
        assert!(all.iter().all(|(id, _)| *id != 1 && *id != 5));
        for w in all.windows(2) {
            assert!(w[0].1 >= w[1].1);
        }
        assert!(a.similar(5, 0.0).is_empty());
        assert!(a.similar(404, 0.0).is_empty());
    }

    #[test]
    fn alt_detector_needs_shared_features() {
        let mut a = AltDetector::new(0);
        let mut only_aim = BTreeMap::new();
        only_aim.insert("aim".to_string(), 0.9);
        a.update(1, 10, &only_aim);
        a.update(2, 10, &profile(0.9, 150.0, 0.2));
        a.update(3, 10, &profile(0.1, 300.0, 0.9));
        assert!(a.similar(1, -1.0).is_empty());
        assert_eq!(a.similar(2, -1.0).len(), 1);
    }
}
