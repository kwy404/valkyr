//! Community review jury.
//!
//! Trusted players review evidence bundles (for example replays) of
//! suspected cheating. The board assigns a pseudo random but deterministic
//! jury per case, hides votes until the case is closed (to avoid herding),
//! weighs each vote by the trust the game gives the juror and by the
//! juror's measured accuracy, and learns that accuracy from cases with a
//! known answer ("gold" cases) or from decisive verdicts. It also reports
//! pairs of jurors that keep voting together against the majority, a
//! common sign of collusion or brigading.
//!
//! The board only produces verdicts; what to do with them (warnings,
//! bans, appeals) is left to the game.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// A juror's answer for a case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Choice {
    /// The evidence shows cheating.
    Cheating,
    /// The evidence shows legitimate play.
    Clean,
    /// The juror cannot tell.
    Unsure,
}

/// Final verdict of a case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Decision {
    /// A weighted supermajority found cheating.
    Guilty,
    /// A weighted supermajority found legitimate play.
    NotGuilty,
    /// No supermajority either way.
    Inconclusive,
}

/// A reviewer and their track record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Juror {
    /// Account id.
    pub id: u64,
    /// Trust weight in [0, 1] given by the game.
    pub weight: f64,
    /// Number of graded votes that were correct.
    pub correct: f64,
    /// Number of graded votes that were incorrect.
    pub incorrect: f64,
    /// Number of closed cases this juror voted on.
    pub reviewed: u32,
    /// Whether the juror can receive new cases.
    pub active: bool,
}

impl Juror {
    /// Creates an active juror with no history.
    #[must_use]
    pub fn new(id: u64, weight: f64) -> Self {
        Self {
            id,
            weight: clamp_unit(weight),
            correct: 0.0,
            incorrect: 0.0,
            reviewed: 0,
            active: true,
        }
    }

    /// Posterior mean accuracy under a Beta(1 + correct, 1 + incorrect)
    /// model. Starts at 0.5 with no history.
    #[must_use]
    pub fn accuracy(&self) -> f64 {
        (1.0 + self.correct) / (2.0 + self.correct + self.incorrect)
    }

    /// Effective vote weight: trust weight times accuracy.
    #[must_use]
    pub fn vote_weight(&self) -> f64 {
        self.weight * self.accuracy()
    }
}

fn clamp_unit(x: f64) -> f64 {
    if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// One recorded vote.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vote {
    /// Juror account id.
    pub juror: u64,
    /// The answer.
    pub choice: Choice,
    /// Time of the vote in milliseconds (caller supplied clock).
    pub at_ms: u64,
}

/// Result of a closed case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaseOutcome {
    /// Verdict.
    pub decision: Decision,
    /// Total effective weight of `Cheating` votes.
    pub cheating_weight: f64,
    /// Total effective weight of `Clean` votes.
    pub clean_weight: f64,
    /// Number of `Unsure` votes.
    pub unsure: u32,
    /// Total number of votes.
    pub votes: u32,
    /// Close time in milliseconds.
    pub closed_ms: u64,
}

/// A review case about one suspect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Case {
    /// Case id.
    pub id: u64,
    /// Suspect account id.
    pub suspect: u64,
    /// Opaque id of the evidence bundle or replay file.
    pub evidence_ref: String,
    /// Open time in milliseconds.
    pub opened_ms: u64,
    /// Jurors assigned to the case.
    pub assigned: Vec<u64>,
    /// Votes cast so far (hidden from jurors until close).
    pub votes: Vec<Vote>,
    /// Known answer (`true` = cheating) used to grade jurors.
    pub gold: Option<bool>,
    /// Outcome, set once the case is closed.
    pub outcome: Option<CaseOutcome>,
}

impl Case {
    /// Whether the case is still open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    fn has_voted(&self, juror: u64) -> bool {
        self.votes.iter().any(|v| v.juror == juror)
    }
}

/// Board settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReviewConfig {
    /// Target jury size.
    pub jurors_per_case: usize,
    /// Votes needed before a case can close.
    pub min_votes: usize,
    /// Share of decisive weight needed for a verdict.
    pub supermajority: f64,
    /// Minimum accuracy to be assigned, once a juror has reviewed at least
    /// [`ReviewConfig::accuracy_grace`] cases.
    pub min_juror_accuracy: f64,
    /// Number of reviewed cases before the accuracy floor applies.
    pub accuracy_grace: u32,
    /// Maximum number of open cases a juror can hold without voting.
    pub max_open_cases_per_juror: usize,
}

impl Default for ReviewConfig {
    fn default() -> Self {
        Self {
            jurors_per_case: 7,
            min_votes: 5,
            supermajority: 0.7,
            min_juror_accuracy: 0.55,
            accuracy_grace: 10,
            max_open_cases_per_juror: 3,
        }
    }
}

/// Errors returned by the board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReviewError {
    /// No case with this id.
    UnknownCase(u64),
    /// No juror with this id.
    UnknownJuror(u64),
    /// The case is already closed.
    CaseClosed(u64),
    /// The juror is not assigned to the case.
    NotAssigned {
        /// Case id.
        case: u64,
        /// Juror id.
        juror: u64,
    },
    /// The juror already voted on the case.
    AlreadyVoted {
        /// Case id.
        case: u64,
        /// Juror id.
        juror: u64,
    },
    /// Not enough votes to close the case.
    NotEnoughVotes {
        /// Votes cast.
        have: usize,
        /// Votes required.
        need: usize,
    },
    /// No eligible juror could be assigned.
    NoEligibleJurors(u64),
}

impl fmt::Display for ReviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownCase(c) => write!(f, "unknown case {c}"),
            Self::UnknownJuror(j) => write!(f, "unknown juror {j}"),
            Self::CaseClosed(c) => write!(f, "case {c} is closed"),
            Self::NotAssigned { case, juror } => {
                write!(f, "juror {juror} is not assigned to case {case}")
            }
            Self::AlreadyVoted { case, juror } => {
                write!(f, "juror {juror} already voted on case {case}")
            }
            Self::NotEnoughVotes { have, need } => {
                write!(f, "not enough votes to close: {have} of {need}")
            }
            Self::NoEligibleJurors(c) => write!(f, "no eligible jurors for case {c}"),
        }
    }
}

impl std::error::Error for ReviewError {}

/// Two jurors who often vote together against the final majority.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CollusionPair {
    /// Lower juror id.
    pub a: u64,
    /// Higher juror id.
    pub b: u64,
    /// Closed cases where both cast a decisive vote.
    pub shared: u32,
    /// Fraction of shared cases where they voted the same way.
    pub agreement: f64,
    /// Shared cases where both voted the same way against the majority.
    pub against_majority: u32,
}

/// Deterministic splitmix64 generator.
#[derive(Debug, Clone)]
struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform index in `0..n` (n > 0), using rejection to avoid bias.
    fn below(&mut self, n: usize) -> usize {
        let n = n as u64;
        let zone = u64::MAX - (u64::MAX % n);
        loop {
            let v = self.next_u64();
            if v < zone {
                return (v % n) as usize;
            }
        }
    }
}

/// The review board.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReviewBoard {
    /// Settings.
    pub config: ReviewConfig,
    /// Jurors by id.
    pub jurors: BTreeMap<u64, Juror>,
    /// Cases by id.
    pub cases: BTreeMap<u64, Case>,
    /// Id of the next case.
    pub next_case: u64,
}

impl ReviewBoard {
    /// Creates an empty board.
    #[must_use]
    pub fn new(config: ReviewConfig) -> Self {
        Self {
            config,
            jurors: BTreeMap::new(),
            cases: BTreeMap::new(),
            next_case: 1,
        }
    }

    /// Adds a juror, or updates the trust weight of an existing one
    /// (keeping their track record).
    pub fn add_juror(&mut self, id: u64, weight: f64) {
        self.jurors
            .entry(id)
            .and_modify(|j| j.weight = clamp_unit(weight))
            .or_insert_with(|| Juror::new(id, weight));
    }

    /// Activates or deactivates a juror. Returns `false` for unknown ids.
    pub fn set_juror_active(&mut self, id: u64, active: bool) -> bool {
        match self.jurors.get_mut(&id) {
            Some(j) => {
                j.active = active;
                true
            }
            None => false,
        }
    }

    /// Opens a case and returns its id. `gold` is the known answer for
    /// calibration cases (`true` = cheating) and is never shown to jurors.
    pub fn open_case(
        &mut self,
        suspect: u64,
        evidence_ref: &str,
        now_ms: u64,
        gold: Option<bool>,
    ) -> u64 {
        let id = self.next_case.max(1);
        self.next_case = id + 1;
        self.cases.insert(
            id,
            Case {
                id,
                suspect,
                evidence_ref: evidence_ref.to_string(),
                opened_ms: now_ms,
                assigned: Vec::new(),
                votes: Vec::new(),
                gold,
                outcome: None,
            },
        );
        id
    }

    /// Number of open cases where the juror is assigned and has not voted.
    #[must_use]
    pub fn pending_for(&self, juror: u64) -> usize {
        self.cases
            .values()
            .filter(|c| c.is_open() && c.assigned.contains(&juror) && !c.has_voted(juror))
            .count()
    }

    fn eligible(&self, case: &Case, exclusions: &[u64]) -> Vec<u64> {
        let cfg = &self.config;
        self.jurors
            .values()
            .filter(|j| {
                j.active
                    && j.weight > 0.0
                    && j.id != case.suspect
                    && !exclusions.contains(&j.id)
                    && !case.assigned.contains(&j.id)
                    && (j.reviewed < cfg.accuracy_grace || j.accuracy() >= cfg.min_juror_accuracy)
                    && self.pending_for(j.id) < cfg.max_open_cases_per_juror
            })
            .map(|j| j.id)
            .collect()
    }

    /// Fills the jury of an open case up to `jurors_per_case` with a
    /// deterministic pseudo random pick (driven by `seed` and the case id)
    /// among eligible jurors: active, positive weight, not the suspect, not
    /// in `exclusions` (linked accounts, same match, friends), above the
    /// accuracy floor once past the grace period, and under the open case
    /// cap. Returns the newly assigned jurors in pick order; fewer than
    /// requested when the pool is small.
    ///
    /// # Errors
    /// Unknown or closed case, or no eligible juror while seats remain.
    pub fn assign(
        &mut self,
        case_id: u64,
        exclusions: &[u64],
        seed: u64,
    ) -> Result<Vec<u64>, ReviewError> {
        let case = self
            .cases
            .get(&case_id)
            .ok_or(ReviewError::UnknownCase(case_id))?;
        if !case.is_open() {
            return Err(ReviewError::CaseClosed(case_id));
        }
        let need = self
            .config
            .jurors_per_case
            .saturating_sub(case.assigned.len());
        if need == 0 {
            return Ok(Vec::new());
        }
        let mut pool = self.eligible(case, exclusions);
        if pool.is_empty() {
            return Err(ReviewError::NoEligibleJurors(case_id));
        }
        let mut rng = SplitMix64(seed ^ case_id.wrapping_mul(0xD1B5_4A32_D192_ED03));
        let take = need.min(pool.len());
        for i in 0..take {
            let j = i + rng.below(pool.len() - i);
            pool.swap(i, j);
        }
        pool.truncate(take);
        if let Some(case) = self.cases.get_mut(&case_id) {
            case.assigned.extend_from_slice(&pool);
        }
        Ok(pool)
    }

    /// Records a vote.
    ///
    /// # Errors
    /// Unknown case, closed case, juror not assigned, or second vote.
    pub fn vote(
        &mut self,
        case_id: u64,
        juror: u64,
        choice: Choice,
        now_ms: u64,
    ) -> Result<(), ReviewError> {
        let case = self
            .cases
            .get_mut(&case_id)
            .ok_or(ReviewError::UnknownCase(case_id))?;
        if !case.is_open() {
            return Err(ReviewError::CaseClosed(case_id));
        }
        if !case.assigned.contains(&juror) {
            return Err(ReviewError::NotAssigned {
                case: case_id,
                juror,
            });
        }
        if case.has_voted(juror) {
            return Err(ReviewError::AlreadyVoted {
                case: case_id,
                juror,
            });
        }
        case.votes.push(Vote {
            juror,
            choice,
            at_ms: now_ms,
        });
        Ok(())
    }

    /// The outcome, visible only once the case is closed. Votes of open
    /// cases are never exposed through this call so jurors cannot follow
    /// the crowd.
    #[must_use]
    pub fn tally_visible(&self, case_id: u64) -> Option<CaseOutcome> {
        self.cases.get(&case_id)?.outcome.clone()
    }

    /// Closes a case. Each vote weighs `juror.weight * juror.accuracy()`.
    /// The verdict is `Guilty` when the cheating share of decisive weight
    /// reaches the supermajority, `NotGuilty` when the clean share does,
    /// `Inconclusive` otherwise. Voters are then graded against `gold`
    /// when present, else against a decisive verdict; `Unsure` votes are
    /// never graded.
    ///
    /// # Errors
    /// Unknown or closed case, or fewer than `min_votes` votes.
    pub fn close(&mut self, case_id: u64, now_ms: u64) -> Result<CaseOutcome, ReviewError> {
        let case = self
            .cases
            .get(&case_id)
            .ok_or(ReviewError::UnknownCase(case_id))?;
        if !case.is_open() {
            return Err(ReviewError::CaseClosed(case_id));
        }
        let need = self.config.min_votes.max(1);
        if case.votes.len() < need {
            return Err(ReviewError::NotEnoughVotes {
                have: case.votes.len(),
                need,
            });
        }
        let (mut cheat, mut clean, mut unsure) = (0.0, 0.0, 0u32);
        for v in &case.votes {
            let w = self.jurors.get(&v.juror).map_or(0.0, Juror::vote_weight);
            match v.choice {
                Choice::Cheating => cheat += w,
                Choice::Clean => clean += w,
                Choice::Unsure => unsure += 1,
            }
        }
        let decisive = cheat + clean;
        let decision = if decisive <= 0.0 {
            Decision::Inconclusive
        } else if cheat / decisive >= self.config.supermajority {
            Decision::Guilty
        } else if clean / decisive >= self.config.supermajority {
            Decision::NotGuilty
        } else {
            Decision::Inconclusive
        };
        let truth = case.gold.or(match decision {
            Decision::Guilty => Some(true),
            Decision::NotGuilty => Some(false),
            Decision::Inconclusive => None,
        });
        let outcome = CaseOutcome {
            decision,
            cheating_weight: cheat,
            clean_weight: clean,
            unsure,
            votes: u32::try_from(case.votes.len()).unwrap_or(u32::MAX),
            closed_ms: now_ms,
        };
        let votes = case.votes.clone();
        for v in &votes {
            if let Some(j) = self.jurors.get_mut(&v.juror) {
                j.reviewed = j.reviewed.saturating_add(1);
                let said = match v.choice {
                    Choice::Cheating => true,
                    Choice::Clean => false,
                    Choice::Unsure => continue,
                };
                if let Some(t) = truth {
                    if said == t {
                        j.correct += 1.0;
                    } else {
                        j.incorrect += 1.0;
                    }
                }
            }
        }
        if let Some(case) = self.cases.get_mut(&case_id) {
            case.outcome = Some(outcome.clone());
        }
        Ok(outcome)
    }

    /// Pairs of jurors who shared at least `min_shared_cases` closed cases
    /// (both voting decisively) and at least once voted the same way
    /// against the majority. The majority is the verdict for decisive
    /// cases and the heavier side for inconclusive ones (ties have none).
    /// Sorted by `against_majority`, then `agreement`, descending, then
    /// by ids.
    #[must_use]
    pub fn collusion_report(&self, min_shared_cases: u32) -> Vec<CollusionPair> {
        // (shared, agree, against)
        let mut stats: BTreeMap<(u64, u64), (u32, u32, u32)> = BTreeMap::new();
        for case in self.cases.values() {
            let Some(out) = &case.outcome else { continue };
            let majority = match out.decision {
                Decision::Guilty => Some(Choice::Cheating),
                Decision::NotGuilty => Some(Choice::Clean),
                Decision::Inconclusive => {
                    if out.cheating_weight > out.clean_weight {
                        Some(Choice::Cheating)
                    } else if out.clean_weight > out.cheating_weight {
                        Some(Choice::Clean)
                    } else {
                        None
                    }
                }
            };
            let decisive: BTreeMap<u64, Choice> = case
                .votes
                .iter()
                .filter(|v| v.choice != Choice::Unsure)
                .map(|v| (v.juror, v.choice))
                .collect();
            let ids: Vec<(u64, Choice)> = decisive.into_iter().collect();
            for (i, (a, ca)) in ids.iter().enumerate() {
                for (b, cb) in &ids[i + 1..] {
                    let e = stats.entry((*a, *b)).or_insert((0, 0, 0));
                    e.0 += 1;
                    if ca == cb {
                        e.1 += 1;
                        if majority.is_some_and(|m| m != *ca) {
                            e.2 += 1;
                        }
                    }
                }
            }
        }
        let mut out: Vec<CollusionPair> = stats
            .into_iter()
            .filter(|(_, (shared, _, against))| *shared >= min_shared_cases.max(1) && *against > 0)
            .map(|((a, b), (shared, agree, against))| CollusionPair {
                a,
                b,
                shared,
                agreement: f64::from(agree) / f64::from(shared),
                against_majority: against,
            })
            .collect();
        out.sort_by(|x, y| {
            y.against_majority
                .cmp(&x.against_majority)
                .then_with(|| y.agreement.total_cmp(&x.agreement))
                .then_with(|| (x.a, x.b).cmp(&(y.a, y.b)))
        });
        out
    }

    /// Ids of the jurors excluded from a case by `exclusions` plus the
    /// suspect, as a set (helper for callers building exclusion lists).
    #[must_use]
    pub fn excluded_set(&self, case_id: u64, exclusions: &[u64]) -> BTreeSet<u64> {
        let mut s: BTreeSet<u64> = exclusions.iter().copied().collect();
        if let Some(c) = self.cases.get(&case_id) {
            s.insert(c.suspect);
        }
        s
    }

    /// A case by id.
    #[must_use]
    pub fn case(&self, id: u64) -> Option<&Case> {
        self.cases.get(&id)
    }

    /// A juror by id.
    #[must_use]
    pub fn juror(&self, id: u64) -> Option<&Juror> {
        self.jurors.get(&id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(n: u64) -> ReviewBoard {
        let mut b = ReviewBoard::new(ReviewConfig::default());
        for id in 1..=n {
            b.add_juror(id, 1.0);
        }
        b
    }

    /// Opens, assigns and has every assigned juror vote via `pick`.
    fn run_case(
        b: &mut ReviewBoard,
        gold: Option<bool>,
        seed: u64,
        pick: impl Fn(u64) -> Choice,
    ) -> (u64, CaseOutcome) {
        let c = b.open_case(9999, "replay-1", 0, gold);
        let jury = b.assign(c, &[], seed).unwrap();
        for j in jury {
            b.vote(c, j, pick(j), 10).unwrap();
        }
        let out = b.close(c, 20).unwrap();
        (c, out)
    }

    #[test]
    fn honest_jury_reaches_right_verdict() {
        let mut b = board(10);
        let (_, out) = run_case(&mut b, None, 1, |_| Choice::Cheating);
        assert_eq!(out.decision, Decision::Guilty);
        assert_eq!(out.votes, 7);
        let (_, out) = run_case(&mut b, None, 2, |j| {
            if j == 1 {
                Choice::Cheating
            } else {
                Choice::Clean
            }
        });
        assert_eq!(out.decision, Decision::NotGuilty);
        let (_, out) = run_case(&mut b, None, 3, |j| {
            if j % 2 == 0 {
                Choice::Cheating
            } else {
                Choice::Clean
            }
        });
        assert_eq!(out.decision, Decision::Inconclusive);
    }

    #[test]
    fn unsure_votes_count_but_do_not_decide() {
        let mut b = board(7);
        let (_, out) = run_case(&mut b, None, 4, |j| {
            if j <= 4 {
                Choice::Unsure
            } else {
                Choice::Cheating
            }
        });
        assert_eq!(out.unsure, 4);
        assert_eq!(out.decision, Decision::Guilty);
        for j in 1..=4 {
            let juror = b.juror(j).unwrap();
            assert_eq!(juror.reviewed, 1);
            assert_eq!(juror.correct + juror.incorrect, 0.0);
        }
        let (_, out) = run_case(&mut b, None, 5, |_| Choice::Unsure);
        assert_eq!(out.decision, Decision::Inconclusive);
    }

    #[test]
    fn low_accuracy_jurors_lose_weight_on_gold_cases() {
        let mut b = ReviewBoard::new(ReviewConfig {
            jurors_per_case: 5,
            min_votes: 4,
            ..ReviewConfig::default()
        });
        for id in 1..=5 {
            b.add_juror(id, 1.0);
        }
        for k in 0..12 {
            let gold = k % 2 == 0;
            run_case(&mut b, Some(gold), k, |j| {
                let right = if gold {
                    Choice::Cheating
                } else {
                    Choice::Clean
                };
                let wrong = if gold {
                    Choice::Clean
                } else {
                    Choice::Cheating
                };
                if j == 5 {
                    wrong
                } else {
                    right
                }
            });
        }
        let bad = b.juror(5).unwrap();
        let good = b.juror(1).unwrap();
        assert!(bad.accuracy() < 0.1, "{}", bad.accuracy());
        assert!(good.accuracy() > 0.9);
        assert!(bad.vote_weight() < good.vote_weight());
        // Past the grace period the bad juror is no longer eligible.
        let c = b.open_case(9999, "r", 0, None);
        let jury = b.assign(c, &[], 77).unwrap();
        assert!(!jury.contains(&5));
        assert_eq!(jury.len(), 4);
    }

    #[test]
    fn gold_overrides_wrong_majority_for_grading() {
        let mut b = board(7);
        let (_, out) = run_case(&mut b, Some(false), 6, |_| Choice::Cheating);
        assert_eq!(out.decision, Decision::Guilty);
        assert_eq!(b.juror(1).unwrap().incorrect, 1.0);
    }

    #[test]
    fn vote_rules() {
        let mut b = board(10);
        let c = b.open_case(9999, "r", 0, None);
        let jury = b.assign(c, &[], 1).unwrap();
        let outsider = (1..=10).find(|j| !jury.contains(j)).unwrap();
        assert_eq!(
            b.vote(c, outsider, Choice::Clean, 1),
            Err(ReviewError::NotAssigned {
                case: c,
                juror: outsider
            })
        );
        b.vote(c, jury[0], Choice::Clean, 1).unwrap();
        assert_eq!(
            b.vote(c, jury[0], Choice::Cheating, 2),
            Err(ReviewError::AlreadyVoted {
                case: c,
                juror: jury[0]
            })
        );
        assert_eq!(
            b.close(c, 3),
            Err(ReviewError::NotEnoughVotes { have: 1, need: 5 })
        );
        for j in &jury[1..] {
            b.vote(c, *j, Choice::Clean, 4).unwrap();
        }
        b.close(c, 5).unwrap();
        assert_eq!(b.close(c, 6), Err(ReviewError::CaseClosed(c)));
        assert_eq!(
            b.vote(c, jury[0], Choice::Clean, 7),
            Err(ReviewError::CaseClosed(c))
        );
        assert_eq!(
            b.vote(42, 1, Choice::Clean, 7),
            Err(ReviewError::UnknownCase(42))
        );
        assert!(ReviewError::UnknownCase(42).to_string().contains("42"));
    }

    #[test]
    fn votes_hidden_before_close() {
        let mut b = board(7);
        let c = b.open_case(9999, "r", 0, None);
        let jury = b.assign(c, &[], 1).unwrap();
        for j in &jury {
            b.vote(c, *j, Choice::Cheating, 1).unwrap();
            assert_eq!(b.tally_visible(c), None);
        }
        let out = b.close(c, 2).unwrap();
        assert_eq!(b.tally_visible(c), Some(out));
        assert_eq!(b.tally_visible(404), None);
    }

    #[test]
    fn colluding_pair_detected() {
        let mut b = board(9);
        for k in 0..8 {
            run_case(&mut b, None, k, |j| {
                if j == 3 || j == 7 {
                    Choice::Clean
                } else {
                    Choice::Cheating
                }
            });
        }
        let report = b.collusion_report(3);
        assert!(!report.is_empty());
        let top = &report[0];
        assert_eq!((top.a, top.b), (3, 7));
        assert_eq!(top.agreement, 1.0);
        assert_eq!(top.against_majority, top.shared);
        assert!(report
            .iter()
            .all(|p| p.a == 3 || p.b == 3 || p.a == 7 || p.b == 7));
    }

    #[test]
    fn exclusions_and_eligibility_respected() {
        let mut b = board(12);
        b.add_juror(9999, 1.0); // the suspect is also a juror
        b.set_juror_active(2, false);
        b.add_juror(3, 0.0);
        assert!(!b.set_juror_active(404, true));
        for seed in 0..20 {
            let c = b.open_case(9999, "r", 0, None);
            let jury = b.assign(c, &[1, 4], seed).unwrap();
            for bad in [1, 2, 3, 4, 9999] {
                assert!(!jury.contains(&bad), "seed {seed} picked {bad}");
            }
            let unique: BTreeSet<u64> = jury.iter().copied().collect();
            assert_eq!(unique.len(), jury.len());
            // close nothing: cases stay open, exercising the open case cap
            if b.cases.values().filter(|c| c.is_open()).count() > 2 {
                break;
            }
        }
        assert!(b.excluded_set(1, &[5]).contains(&9999));
    }

    #[test]
    fn open_case_cap_limits_assignment() {
        let mut b = ReviewBoard::new(ReviewConfig {
            jurors_per_case: 3,
            max_open_cases_per_juror: 1,
            ..ReviewConfig::default()
        });
        for id in 1..=3 {
            b.add_juror(id, 1.0);
        }
        let c1 = b.open_case(100, "a", 0, None);
        assert_eq!(b.assign(c1, &[], 0).unwrap().len(), 3);
        let c2 = b.open_case(100, "b", 0, None);
        assert_eq!(b.assign(c2, &[], 0), Err(ReviewError::NoEligibleJurors(c2)));
        b.vote(c1, 1, Choice::Clean, 1).unwrap();
        assert_eq!(b.assign(c2, &[], 0).unwrap(), vec![1]);
        assert_eq!(b.assign(404, &[], 0), Err(ReviewError::UnknownCase(404)));
    }

    #[test]
    fn deterministic_for_same_seed() {
        let mut a = board(30);
        let mut b = board(30);
        let ca = a.open_case(9999, "r", 0, None);
        let cb = b.open_case(9999, "r", 0, None);
        let ja = a.assign(ca, &[], 12345).unwrap();
        let jb = b.assign(cb, &[], 12345).unwrap();
        assert_eq!(ja, jb);
        assert_eq!(ja.len(), 7);
        let mut c = board(30);
        let cc = c.open_case(9999, "r", 0, None);
        let jc = c.assign(cc, &[], 54321).unwrap();
        assert_ne!(ja, jc);
        let json = serde_json::to_string(&a).unwrap();
        let back: ReviewBoard = serde_json::from_str(&json).unwrap();
        assert_eq!(back.case(ca), a.case(ca));
    }
}
