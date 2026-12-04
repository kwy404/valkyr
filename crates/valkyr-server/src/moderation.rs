//! Ban, warning, kick, appeal and ban wave records, independent of HTTP.
//!
//! Scopes: a ban applies in its scope only. `global` applies everywhere;
//! `game:<id>`, `server:<id>` and `league:<id>` apply when the game server
//! asks for that scope (it may pass several, for example its game, its
//! server and its league). Queued bans wait for a ban wave and are only
//! visible to moderators.

use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use valkyr_core::PlayerId;

/// Warnings, kicks and waves kept in memory and on disk.
pub const HISTORY_CAP: usize = 10_000;

/// True for `global`, `game:<id>`, `server:<id>` and `league:<id>` with an
/// id of 1 to 64 characters of `A-Z a-z 0-9 - _ .`.
pub fn valid_scope(s: &str) -> bool {
    if s == "global" {
        return true;
    }
    let Some((kind, id)) = s.split_once(':') else {
        return false;
    };
    matches!(kind, "game" | "server" | "league")
        && !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Parses a comma separated scope list (`?scope=game:a,server:b`).
///
/// # Errors
/// The first invalid scope.
pub fn parse_scopes(q: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for s in q.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if !valid_scope(s) {
            return Err(format!(
                "scope '{s}' is not global, game:<id>, server:<id> or league:<id>"
            ));
        }
        out.push(s.to_string());
    }
    Ok(out)
}

/// Does a record with `scope` apply to a request for `scopes`? An empty
/// request list matches every scope; `global` records match every request.
pub fn scope_applies(scope: &str, scopes: &[String]) -> bool {
    scopes.is_empty() || scope == "global" || scopes.iter().any(|s| s == scope)
}

/// Persisted moderation state.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    /// Bans by id.
    pub bans: BTreeMap<u64, Ban>,
    /// Appeals by id.
    pub appeals: BTreeMap<u64, Appeal>,
    /// Recent warnings.
    pub warnings: VecDeque<Warning>,
    /// Recent kicks.
    pub kicks: VecDeque<Kick>,
    /// Recent waves.
    pub waves: VecDeque<Wave>,
    /// Next scheduled wave in interval mode.
    pub next_wave_ms: Option<u64>,
    /// Id counters.
    pub next_ban: u64,
    /// Id counters.
    pub next_appeal: u64,
    /// Id counters.
    pub next_warning: u64,
    /// Id counters.
    pub next_kick: u64,
    /// Id counters.
    pub next_wave: u64,
}

fn bump(c: &mut u64) -> u64 {
    *c = (*c).max(1);
    let id = *c;
    *c += 1;
    id
}

fn push_capped<T>(q: &mut VecDeque<T>, v: T) {
    q.push_back(v);
    while q.len() > HISTORY_CAP {
        q.pop_front();
    }
}

impl Store {
    /// Allocates a ban id.
    pub fn ban_id(&mut self) -> u64 {
        bump(&mut self.next_ban)
    }
    /// Allocates an appeal id.
    pub fn appeal_id(&mut self) -> u64 {
        bump(&mut self.next_appeal)
    }
    /// Stores a warning, assigning its id.
    pub fn add_warning(&mut self, mut w: Warning) -> Warning {
        w.id = bump(&mut self.next_warning);
        push_capped(&mut self.warnings, w.clone());
        w
    }
    /// Stores a kick, assigning its id.
    pub fn add_kick(&mut self, mut k: Kick) -> Kick {
        k.id = bump(&mut self.next_kick);
        push_capped(&mut self.kicks, k.clone());
        k
    }
    /// Stores a wave, assigning its id.
    pub fn add_wave(&mut self, mut w: Wave) -> Wave {
        w.id = bump(&mut self.next_wave);
        push_capped(&mut self.waves, w.clone());
        w
    }

    /// Bans of a player in effect at `now` in `scopes`.
    pub fn in_effect(&self, player: PlayerId, scopes: &[String], now: u64) -> Vec<&Ban> {
        self.bans
            .values()
            .filter(|b| b.player == player && b.status == BanStatus::Active)
            .filter(|b| b.expires_ms.is_none_or_after(now))
            .filter(|b| scope_applies(&b.scope, scopes))
            .collect()
    }

    /// Strongest queued or active ban kind of a player in exactly `scope`.
    pub fn strongest_pending(&self, player: PlayerId, scope: &str) -> Option<BanKind> {
        self.bans
            .values()
            .filter(|b| b.player == player && b.scope == scope)
            .filter(|b| matches!(b.status, BanStatus::Queued | BanStatus::Active))
            .map(|b| b.kind)
            .max()
    }

    /// Marks temporary bans past their end as expired and returns them.
    pub fn expire(&mut self, now: u64) -> Vec<Ban> {
        let mut out = Vec::new();
        for b in self.bans.values_mut() {
            if b.status == BanStatus::Active && b.expires_ms.is_some_and(|e| e <= now) {
                b.status = BanStatus::Expired;
                b.ended_ms = b.expires_ms;
                out.push(b.summary());
            }
        }
        out
    }

    /// Queued ban ids due at `now` (all queued ones with `all`).
    pub fn due(&self, now: u64, all: bool) -> Vec<u64> {
        self.bans
            .values()
            .filter(|b| b.status == BanStatus::Queued)
            .filter(|b| all || b.activates_ms.is_some_and(|t| t <= now))
            .map(|b| b.id)
            .collect()
    }

    /// Activates a ban at `now`. Returns the updated ban.
    pub fn activate(&mut self, id: u64, now: u64, wave: Option<u64>) -> Option<Ban> {
        let b = self.bans.get_mut(&id)?;
        b.status = BanStatus::Active;
        b.started_ms = Some(now);
        b.activates_ms = None;
        b.wave_id = wave;
        b.expires_ms = match b.kind {
            BanKind::Temporary => b
                .duration_secs
                .map(|d| now.saturating_add(d.saturating_mul(1000))),
            _ => None,
        };
        Some(b.clone())
    }

    /// Open appeal of a ban, if any.
    pub fn open_appeal(&self, ban: u64) -> Option<&Appeal> {
        self.appeals
            .values()
            .find(|a| a.ban_id == ban && a.status == AppealStatus::Open)
    }

    /// Warnings of a player in `scopes`.
    pub fn warnings_of(&self, player: PlayerId, scopes: &[String]) -> usize {
        self.warnings
            .iter()
            .filter(|w| w.player == player && scope_applies(&w.scope, scopes))
            .count()
    }

    /// Earliest activation among queued bans.
    pub fn earliest_queued(&self) -> Option<u64> {
        self.bans
            .values()
            .filter(|b| b.status == BanStatus::Queued)
            .filter_map(|b| b.activates_ms)
            .min()
    }
}

trait NoneOrAfter {
    fn is_none_or_after(&self, now: u64) -> bool;
}

impl NoneOrAfter for Option<u64> {
    fn is_none_or_after(&self, now: u64) -> bool {
        match self {
            None => true,
            Some(t) => *t > now,
        }
    }
}

/// Ban evasion risk for `n` shared identifier kinds with banned accounts.
pub fn evasion_risk(n: usize) -> f64 {
    1.0 - 0.5f64.powi(n.min(64) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ban(store: &mut Store, player: u64, kind: BanKind, scope: &str) -> u64 {
        let id = store.ban_id();
        store.bans.insert(
            id,
            Ban {
                id,
                player,
                kind,
                scope: scope.into(),
                reason: "r".into(),
                status: BanStatus::Queued,
                source: BanSource::Manual,
                created_by: "ops".into(),
                created_ms: 0,
                activates_ms: Some(100),
                started_ms: None,
                duration_secs: Some(60),
                expires_ms: None,
                wave_id: None,
                ended_ms: None,
                end_reason: None,
                match_id: None,
                evidence: None,
            },
        );
        id
    }

    #[test]
    fn scopes() {
        assert!(valid_scope("global"));
        assert!(valid_scope("game:arena-2"));
        assert!(valid_scope("league:pro.eu"));
        assert!(!valid_scope("game:"));
        assert!(!valid_scope("planet:earth"));
        assert!(!valid_scope("server:a b"));
        assert_eq!(
            parse_scopes("game:a, server:b,").unwrap(),
            vec!["game:a".to_string(), "server:b".to_string()]
        );
        assert!(parse_scopes("game:a,nope").is_err());
        let q = vec!["game:a".to_string()];
        assert!(scope_applies("global", &q));
        assert!(scope_applies("game:a", &q));
        assert!(!scope_applies("game:b", &q));
        assert!(scope_applies("game:b", &[]));
    }

    #[test]
    fn lifecycle() {
        let mut s = Store::default();
        let a = ban(&mut s, 7, BanKind::Temporary, "game:a");
        let b = ban(&mut s, 7, BanKind::Shadow, "global");
        assert_eq!((a, b), (1, 2));
        assert!(s.in_effect(7, &[], 0).is_empty(), "queued is not in effect");
        assert_eq!(s.due(50, false), Vec::<u64>::new());
        assert_eq!(s.due(100, false), vec![1, 2]);
        assert_eq!(s.earliest_queued(), Some(100));
        s.activate(a, 100, Some(1)).unwrap();
        assert_eq!(s.bans[&a].expires_ms, Some(60_100));
        assert_eq!(s.in_effect(7, &["game:a".into()], 200).len(), 1);
        assert!(s.in_effect(7, &["game:b".into()], 200).is_empty());
        assert_eq!(s.strongest_pending(7, "game:a"), Some(BanKind::Temporary));
        assert!(s.expire(60_099).is_empty());
        let gone = s.expire(60_100);
        assert_eq!(gone.len(), 1);
        assert_eq!(s.bans[&a].status, BanStatus::Expired);
        assert_eq!(evasion_risk(0), 0.0);
        assert_eq!(evasion_risk(2), 0.75);
    }
}
