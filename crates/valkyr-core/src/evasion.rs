//! Ban evasion check: behavioral fingerprint similarity to banned profiles.
//!
//! A banned player who comes back on a new account usually brings their
//! play style along: sensitivity (mouse step and turn rates), accuracy,
//! reaction, how they move. This module keeps the smoothed per account
//! gameplay feature profile of banned accounts (registered by the
//! operator) and compares every other account against them at the end of
//! each match.
//!
//! The check is opt in and fully operator controlled: nothing is compared
//! until [`crate::engine::Engine::set_evasion`] turns it on, and only
//! profiles the operator registers are treated as banned.
//!
//! Privacy: the fingerprint is built only from the gameplay features the
//! engine already measures per match (aim, movement and information
//! statistics). No hardware identifiers, network addresses, names, chat
//! or other personal data are used or stored here, and a profile is a
//! short list of averaged numbers that cannot be turned back into a
//! recording. Operators should still treat registered profiles as
//! moderation records (retention, deletion on appeal) and should never
//! act on this signal alone: its default trust weight is low, it is in the
//! account evidence group (so it cannot stack with alt or link signals)
//! and two different people can play alike.
//!
//! Similarity: each feature is standardized with the spread of the
//! observed account population, then the root mean square difference over
//! the shared features is the distance and the cosine of the standardized
//! (population centered) vectors is the direction agreement. A match needs
//! both a small distance and an agreeing direction, enough shared
//! features, and enough matches on both profiles.

use crate::event::PlayerId;
use crate::flag::{Category, Evidence, Flag};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Ban evasion check settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EvasionConfig {
    /// Matches an account (and a banned profile) needs before comparing.
    pub min_matches: u32,
    /// Accounts observed before the population spread is trusted.
    pub min_population: u32,
    /// Features that must be shared and varying in the population.
    pub min_features: usize,
    /// Largest root mean square z distance that counts as a match.
    pub max_distance: f64,
    /// Smallest cosine of the centered z vectors that counts as a match.
    pub min_cosine: f64,
    /// Features to compare; empty compares every measured feature.
    pub features: Vec<String>,
    /// Flag severity at the largest allowed distance (rises to 1 at 0).
    pub base_severity: f64,
}

impl Default for EvasionConfig {
    fn default() -> Self {
        Self {
            min_matches: 5,
            min_population: 30,
            min_features: 6,
            max_distance: 0.35,
            min_cosine: 0.9,
            features: Vec::new(),
            base_severity: 0.3,
        }
    }
}

/// Smoothed gameplay profile of a banned account.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BannedProfile {
    /// Banned account.
    pub account: PlayerId,
    /// Matches folded into the profile.
    pub matches: u32,
    /// Smoothed feature values.
    pub features: BTreeMap<String, f64>,
    /// Free text from the operator (case id, reason).
    #[serde(default)]
    pub note: String,
}

/// A banned profile an account resembles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvasionMatch {
    /// Banned account.
    pub banned: PlayerId,
    /// Root mean square z distance (smaller is closer).
    pub distance: f64,
    /// Cosine of the centered z vectors.
    pub cosine: f64,
    /// Features compared.
    pub features: usize,
    /// Features with the smallest z difference, `(name, |dz|)`.
    pub closest: Vec<(String, f64)>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Moments {
    n: f64,
    mean: f64,
    m2: f64,
}

impl Moments {
    fn push(&mut self, x: f64) {
        self.n += 1.0;
        let d = x - self.mean;
        self.mean += d / self.n;
        self.m2 += d * (x - self.mean);
    }
    fn sd(&self) -> f64 {
        if self.n < 2.0 {
            0.0
        } else {
            (self.m2 / self.n).sqrt()
        }
    }
}

/// Banned profiles plus the population spread used to compare them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EvasionChecker {
    /// Settings.
    pub config: EvasionConfig,
    banned: BTreeMap<PlayerId, BannedProfile>,
    population: BTreeMap<String, Moments>,
    accounts: BTreeMap<PlayerId, ()>,
}

impl EvasionChecker {
    /// Empty checker.
    #[must_use]
    pub fn new(config: EvasionConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    /// Registers (or replaces) a banned profile. Non finite and unselected
    /// features are dropped.
    pub fn register(&mut self, mut profile: BannedProfile) {
        let keep = |k: &String| self.config.features.is_empty() || self.config.features.contains(k);
        profile.features.retain(|k, v| v.is_finite() && keep(k));
        self.banned.insert(profile.account, profile);
    }

    /// Removes a banned profile (for example after a successful appeal).
    pub fn unregister(&mut self, account: PlayerId) -> Option<BannedProfile> {
        self.banned.remove(&account)
    }

    /// Registered banned profiles.
    pub fn banned(&self) -> impl Iterator<Item = &BannedProfile> {
        self.banned.values()
    }

    /// Distinct accounts folded into the population spread.
    #[must_use]
    pub fn population_size(&self) -> usize {
        self.accounts.len()
    }

    /// Folds one account profile into the population spread. Profiles with
    /// fewer than `min_matches` matches are ignored.
    pub fn observe(&mut self, account: PlayerId, matches: u32, features: &BTreeMap<String, f64>) {
        if matches < self.config.min_matches {
            return;
        }
        self.accounts.insert(account, ());
        for (k, v) in features {
            if v.is_finite() {
                self.population.entry(k.clone()).or_default().push(*v);
            }
        }
    }

    /// Compares one account profile against every banned profile; closest
    /// first. Empty until the population is large enough, for accounts
    /// with too few matches and for banned accounts themselves.
    #[must_use]
    pub fn check(
        &self,
        account: PlayerId,
        matches: u32,
        features: &BTreeMap<String, f64>,
    ) -> Vec<EvasionMatch> {
        let c = &self.config;
        if matches < c.min_matches
            || (self.accounts.len() as u32) < c.min_population
            || self.banned.contains_key(&account)
        {
            return Vec::new();
        }
        let mut out = Vec::new();
        for b in self.banned.values() {
            if b.matches < c.min_matches {
                continue;
            }
            let mut diffs = Vec::new();
            let (mut dot, mut na, mut nb, mut sq) = (0.0, 0.0, 0.0, 0.0);
            for (k, va) in features {
                let Some(vb) = b.features.get(k) else {
                    continue;
                };
                let Some(m) = self.population.get(k) else {
                    continue;
                };
                let sd = m.sd();
                if !va.is_finite() || sd <= 1e-9 {
                    continue;
                }
                let za = (va - m.mean) / sd;
                let zb = (vb - m.mean) / sd;
                dot += za * zb;
                na += za * za;
                nb += zb * zb;
                sq += (za - zb) * (za - zb);
                diffs.push((k.clone(), (za - zb).abs()));
            }
            if diffs.len() < c.min_features.max(1) {
                continue;
            }
            let distance = (sq / diffs.len() as f64).sqrt();
            let cosine = if na > 0.0 && nb > 0.0 {
                dot / (na.sqrt() * nb.sqrt())
            } else {
                0.0
            };
            if distance <= c.max_distance && cosine >= c.min_cosine {
                diffs.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
                let n = diffs.len();
                diffs.truncate(3);
                out.push(EvasionMatch {
                    banned: b.account,
                    distance,
                    cosine,
                    features: n,
                    closest: diffs,
                });
            }
        }
        out.sort_by(|a, b| {
            a.distance
                .total_cmp(&b.distance)
                .then_with(|| a.banned.cmp(&b.banned))
        });
        out
    }

    /// The `account.evasion` flag for the closest match, if any.
    #[must_use]
    pub fn flag(&self, account: PlayerId, now_ms: u64, matches: &[EvasionMatch]) -> Option<Flag> {
        let m = matches.first()?;
        let c = &self.config;
        let closeness = 1.0 - (m.distance / c.max_distance.max(1e-9)).clamp(0.0, 1.0);
        let severity = (c.base_severity + (1.0 - c.base_severity) * closeness).clamp(0.0, 1.0);
        let mut ev = vec![
            Evidence::new("fingerprint_distance", m.distance, c.max_distance, "z rms"),
            Evidence::info("fingerprint_cosine", m.cosine, "cosine"),
            Evidence::info("features_compared", m.features as f64, "count"),
            Evidence::info("banned_profiles_matched", matches.len() as f64, "count"),
        ];
        for (k, d) in &m.closest {
            ev.push(Evidence::info(&format!("{} dz", k), *d, "z"));
        }
        Some(Flag::new(
            "account.evasion",
            Category::Account,
            account,
            now_ms,
            severity,
            format!(
                "gameplay fingerprint close to banned account {} (distance {:.2}, cosine {:.2}, {} features)",
                m.banned, m.distance, m.cosine, m.features
            ),
            ev,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rng(state: &mut u64) -> f64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn profile(s: &mut u64) -> BTreeMap<String, f64> {
        (0..8)
            .map(|k| (format!("f{}", k), rng(s) * 2.0 - 1.0))
            .collect()
    }

    fn checker() -> (EvasionChecker, u64) {
        let mut s = 7u64;
        let mut c = EvasionChecker::new(EvasionConfig::default());
        for id in 100..160 {
            let p = profile(&mut s);
            c.observe(id, 20, &p);
        }
        (c, s)
    }

    #[test]
    fn close_profile_matches_and_strangers_do_not() {
        let (mut c, mut s) = checker();
        let banned = profile(&mut s);
        c.register(BannedProfile {
            account: 1,
            matches: 20,
            features: banned.clone(),
            note: "case 9".into(),
        });
        let near: BTreeMap<String, f64> = banned
            .iter()
            .map(|(k, v)| (k.clone(), v + (rng(&mut s) - 0.5) * 0.05))
            .collect();
        let hits = c.check(2, 20, &near);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].banned, 1);
        let f = c.flag(2, 5, &hits).expect("flag");
        assert_eq!(f.rule, "account.evasion");
        // Random other accounts almost never match.
        let mut false_hits = 0;
        for id in 200..400 {
            if !c.check(id, 20, &profile(&mut s)).is_empty() {
                false_hits += 1;
            }
        }
        assert!(false_hits <= 2, "{}", false_hits);
        // The banned account itself and young accounts are not compared.
        assert!(c.check(1, 20, &banned).is_empty());
        assert!(c.check(3, 2, &near).is_empty());
        assert!(c.unregister(1).is_some());
        assert!(c.check(2, 20, &near).is_empty());
    }

    #[test]
    fn engine_check_is_opt_in() {
        let mut e = crate::engine::Engine::default();
        let p = BannedProfile {
            account: 1,
            matches: 20,
            features: BTreeMap::new(),
            note: String::new(),
        };
        assert!(!e.register_banned_profile(p.clone()));
        assert!(e.evasion().is_none());
        e.set_evasion(Some(EvasionConfig::default()));
        assert!(e.register_banned_profile(p));
        assert_eq!(e.evasion().map(|c| c.banned().count()), Some(1));
        assert!(e.register_banned_account(5, "x").is_none(), "no history");
        e.set_evasion(None);
        assert!(e.evasion().is_none());
    }

    #[test]
    fn needs_population_and_features() {
        let mut c = EvasionChecker::new(EvasionConfig::default());
        let mut s = 3u64;
        let p = profile(&mut s);
        c.register(BannedProfile {
            account: 1,
            matches: 20,
            features: p.clone(),
            note: String::new(),
        });
        assert!(c.check(2, 20, &p).is_empty(), "no population yet");
        let (mut c, _) = checker();
        let few: BTreeMap<String, f64> = p.iter().take(3).map(|(k, v)| (k.clone(), *v)).collect();
        c.register(BannedProfile {
            account: 1,
            matches: 20,
            features: few.clone(),
            note: String::new(),
        });
        assert!(c.check(2, 20, &few).is_empty(), "too few features");
    }
}
