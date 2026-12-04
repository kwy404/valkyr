//! Service state and the operations behind every endpoint, independent of
//! HTTP so they can be tested directly.
//!
//! Clocks: match engines see the `server_time_ms` of the events the game
//! sends (its own clock). The global trust ledger, verdict history, action
//! queue, sessions and review board use the valkyr-server wall clock (Unix
//! milliseconds), because trust must decay consistently across matches that
//! may come from different game servers.

use crate::audit::AuditLog;
use crate::auth::{KeyStore, Principal};
use crate::config::{ServerConfig, StorageBackend};
use crate::limits::{Idempotency, RateLimiter};
use crate::metrics::Metrics;
use crate::moderation::Store;
use crate::storage::{KeyRecord, LinkState, Snapshot, Storage};
use crate::stream::Hub;
use crate::types::*;
use crate::webhook::{
    envelope, event_id, Dispatcher, EVENT_ACTION, EVENT_REVIEW_CLOSED, EVENT_VERDICT,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};
use valkyr_client::{SessionVerifier, VerifierConfig};
use valkyr_core::account::AccountLinker;
use valkyr_core::review::{ReviewBoard, ReviewError};
use valkyr_core::stats::PopulationStats;
use valkyr_core::{
    Action, ClientReport, Engine, Event, EvidenceBundle, Flag, MatchEnd, PlayerId, TrustLedger,
    TrustReport, Verdict, World,
};

#[path = "state_ops.rs"]
mod ops;
pub use ops::{parse_appeal_status, parse_status};

/// Wall clock source in Unix milliseconds (replaceable in tests).
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

/// An API error: HTTP status, stable code and message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiError {
    /// HTTP status.
    pub status: u16,
    /// Snake case code.
    pub code: &'static str,
    /// Explanation.
    pub message: String,
    /// Seconds for the `Retry-After` header (429 answers).
    pub retry_after: Option<u64>,
}

impl ApiError {
    /// Builds an error.
    pub fn new(status: u16, code: &'static str, message: impl Into<String>) -> ApiError {
        ApiError {
            status,
            code,
            message: message.into(),
            retry_after: None,
        }
    }
    /// 409 with a code.
    pub fn conflict(code: &'static str, m: impl Into<String>) -> ApiError {
        ApiError::new(409, code, m)
    }
    /// 400 `bad_request`.
    pub fn bad_request(m: impl Into<String>) -> ApiError {
        ApiError::new(400, "bad_request", m)
    }
    /// 404 `not_found`.
    pub fn not_found(m: impl Into<String>) -> ApiError {
        ApiError::new(404, "not_found", m)
    }
    /// 403 `forbidden`.
    pub fn forbidden(m: impl Into<String>) -> ApiError {
        ApiError::new(403, "forbidden", m)
    }
}

impl From<ReviewError> for ApiError {
    fn from(e: ReviewError) -> Self {
        let (status, code) = match &e {
            ReviewError::UnknownCase(_) => (404, "unknown_case"),
            ReviewError::UnknownJuror(_) => (404, "unknown_juror"),
            ReviewError::CaseClosed(_) => (409, "case_closed"),
            ReviewError::NotAssigned { .. } => (403, "not_assigned"),
            ReviewError::AlreadyVoted { .. } => (409, "already_voted"),
            ReviewError::NotEnoughVotes { .. } => (409, "not_enough_votes"),
            ReviewError::NoEligibleJurors(_) => (409, "no_eligible_jurors"),
        };
        ApiError::new(status, code, e.to_string())
    }
}

struct MatchState {
    engine: Engine,
    last_event_ms: u64,
    last_active_ms: u64,
}

struct SessionState {
    player: PlayerId,
    verifier: SessionVerifier,
    last_active_ms: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct ReviewFile {
    board: ReviewBoard,
    evidence: BTreeMap<u64, EvidenceBundle>,
}

#[derive(Default, Serialize, Deserialize)]
struct MetaFile {
    next_action_id: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct GuardFile {
    seqs: BTreeMap<String, u64>,
}

struct Core {
    matches: HashMap<String, MatchState>,
    ledger: TrustLedger,
    population: PopulationStats,
    history: HashMap<PlayerId, VecDeque<Verdict>>,
    actions: VecDeque<ActionItem>,
    next_action_id: u64,
    last_decision: HashMap<PlayerId, (Action, u64)>,
    sessions: HashMap<String, SessionState>,
    client_engine: Engine,
    review: ReviewBoard,
    evidence: BTreeMap<u64, EvidenceBundle>,
    bans: Store,
    linker: Option<AccountLinker>,
    guard_seq: BTreeMap<String, u64>,
    signals: HashMap<PlayerId, VecDeque<GuardSignalRecord>>,
    evasion_flagged: HashMap<PlayerId, u64>,
    last_prune_ms: u64,
}

/// Something to send once the state lock is released.
enum Outbound {
    Hook(&'static str, Value, Option<Action>),
    Audit(String, String, String),
}

/// The service: configuration, keys, metrics, audit log, webhooks and the
/// locked core state.
pub struct App {
    /// Configuration.
    pub config: ServerConfig,
    /// API keys.
    pub keys: KeyStore,
    /// Metrics.
    pub metrics: Arc<Metrics>,
    /// Audit log.
    pub audit: AuditLog,
    /// Webhook dispatcher.
    pub webhooks: Dispatcher,
    /// Live event streams.
    pub stream: Hub,
    /// Per key rate limits.
    pub limiter: RateLimiter,
    /// Stored responses by idempotency key.
    pub idempotency: Idempotency,
    /// Set when the server shuts down (ends live streams).
    pub stopping: Arc<AtomicBool>,
    /// Where state is saved (`[storage]`).
    pub storage: Arc<dyn Storage>,
    guard_keys: Vec<(String, ed25519_dalek::VerifyingKey)>,
    rates: HashMap<String, (f64, f64)>,
    verifier_config: VerifierConfig,
    core: Mutex<Core>,
    clock: Clock,
}

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App").finish_non_exhaustive()
    }
}

/// Characters allowed in a match id.
pub fn valid_match_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'))
}

impl App {
    /// Builds the service state: opens and migrates the `[storage]` backend
    /// and loads the saved state.
    ///
    /// # Errors
    /// A database that cannot be opened or migrated, corrupt saved state,
    /// or an audit log that cannot be opened.
    pub fn new(config: ServerConfig, clock: Option<Clock>) -> Result<App, String> {
        let clock = clock.unwrap_or_else(|| Arc::new(crate::now_ms));
        let metrics = Arc::new(Metrics::default());
        let storage = crate::storage::open_and_migrate(&config).map_err(|e| e.to_string())?;
        let now0 = clock();
        let se = |e: crate::storage::StorageError| e.to_string();
        // The files backend keeps the JSON lines audit log of earlier
        // versions; the databases keep an audit table (plus the file when
        // server.audit_log is set explicitly).
        let audit_file = if config.storage.backend == StorageBackend::Files {
            config.audit_path()
        } else {
            config.server.audit_log.clone()
        };
        let mut audit = match audit_file {
            Some(p) => AuditLog::open(&p, config.server.audit_tail)
                .map_err(|e| format!("cannot open audit log {}: {e}", p.display()))?,
            None => AuditLog::memory(config.server.audit_tail),
        };
        if let Some(tail) = storage.recent_audit(config.server.audit_tail).map_err(se)? {
            audit.replace_tail(tail.into_iter().rev().collect());
        }
        audit.set_sink(storage.clone());
        let engine_cfg = config.engine.clone();
        let mut trust_cfg = crate::guard::with_default_llr(valkyr_core::state::with_default_llr(
            engine_cfg.trust.clone(),
        ));
        trust_cfg.rule_llr = storage.sync_rules(&trust_cfg.rule_llr, now0).map_err(se)?;
        let key_records = storage
            .sync_keys(
                &config
                    .keys
                    .iter()
                    .map(KeyRecord::from_config)
                    .collect::<Vec<_>>(),
                now0,
            )
            .map_err(se)?;
        let hooks = storage.sync_webhooks(&config.webhooks, now0).map_err(se)?;
        let mut core = Core {
            matches: HashMap::new(),
            ledger: TrustLedger::new(trust_cfg),
            population: PopulationStats::new(engine_cfg.population.min_samples),
            history: HashMap::new(),
            actions: VecDeque::new(),
            next_action_id: 1,
            last_decision: HashMap::new(),
            sessions: HashMap::new(),
            client_engine: Engine::new(engine_cfg.clone()),
            review: ReviewBoard::new(config.review.board_config()),
            evidence: BTreeMap::new(),
            bans: Store::default(),
            linker: config
                .links
                .salt
                .filter(|_| config.links.enabled)
                .map(|s| AccountLinker::new(s.0)),
            guard_seq: BTreeMap::new(),
            signals: HashMap::new(),
            evasion_flagged: HashMap::new(),
            last_prune_ms: 0,
        };
        let idempotency = Idempotency::default();
        let snap = storage.load().map_err(se)?;
        let bad = |name: &str, e: serde_json::Error| format!("corrupt {name}: {e}");
        core.ledger.players = snap.trust;
        let keep = config.server.verdict_history;
        core.history = snap
            .history
            .into_iter()
            .map(|(p, v)| {
                let skip = v.len().saturating_sub(keep);
                (p, v.into_iter().skip(skip).collect())
            })
            .collect();
        core.bans = snap.moderation;
        if let (Some(l), Some(s)) = (core.linker.as_mut(), snap.links) {
            l.tokens = s.tokens;
            l.by_account = s.by_account;
            l.last_seen = s.last_seen;
        }
        let doc = |name: &str| snap.documents.get(name).map(String::as_str);
        if let Some(s) = doc("population") {
            let mut p: PopulationStats =
                serde_json::from_str(s).map_err(|e| bad("population", e))?;
            p.min_samples = engine_cfg.population.min_samples;
            core.population = p;
        }
        if let Some(s) = doc("review") {
            let r: ReviewFile = serde_json::from_str(s).map_err(|e| bad("review", e))?;
            core.review = r.board;
            core.review.config = config.review.board_config();
            core.evidence = r.evidence;
        }
        if let Some(s) = doc("meta") {
            let m: MetaFile = serde_json::from_str(s).map_err(|e| bad("meta", e))?;
            core.next_action_id = m.next_action_id.max(1);
        }
        if let Some(s) = doc("guard") {
            let f: GuardFile = serde_json::from_str(s).map_err(|e| bad("guard", e))?;
            core.guard_seq = f.seqs;
        }
        if let Some(s) = doc("idempotency") {
            idempotency
                .load_json(s)
                .map_err(|e| bad("idempotency", e))?;
        }
        let webhooks = Dispatcher::start(hooks, metrics.clone());
        let guard_keys = config
            .guard
            .keys
            .iter()
            .filter_map(|k| {
                ed25519_dalek::VerifyingKey::from_bytes(&k.public_key.0)
                    .ok()
                    .map(|v| (k.id.clone(), v))
            })
            .collect();
        let rates = key_records
            .iter()
            .map(|k| {
                (
                    k.name.clone(),
                    (
                        k.rate_per_sec.unwrap_or(config.server.rate_per_sec),
                        k.rate_burst.unwrap_or(config.server.rate_burst),
                    ),
                )
            })
            .collect();
        Ok(App {
            keys: KeyStore::from_records(&key_records),
            storage,
            verifier_config: config.client.verifier_config(),
            stream: Hub::new(config.stream.max_clients, config.stream.buffer),
            limiter: RateLimiter::default(),
            idempotency,
            stopping: Arc::new(AtomicBool::new(false)),
            guard_keys,
            rates,
            config,
            metrics,
            audit,
            webhooks,
            core: Mutex::new(core),
            clock,
        })
    }

    /// Takes one request token for an authenticated key.
    ///
    /// # Errors
    /// 429 `rate_limited` with `retry_after` when the key is over its limit.
    pub fn check_rate(&self, p: &Principal) -> Result<(), ApiError> {
        let (rate, burst) = self.rates.get(&p.name).copied().unwrap_or((
            self.config.server.rate_per_sec,
            self.config.server.rate_burst,
        ));
        self.limiter
            .check(&p.name, rate, burst, self.now())
            .map_err(|secs| {
                let mut e = ApiError::new(
                    429,
                    "rate_limited",
                    format!("key '{}' is over its rate limit; retry in {secs} s", p.name),
                );
                e.retry_after = Some(secs);
                e
            })
    }

    /// Sends an event to webhooks and live streams.
    pub fn emit(&self, kind: &'static str, data: Value, action: Option<Action>) {
        let env = envelope(kind, &event_id(), self.now(), data.clone());
        self.webhooks.emit_envelope(kind, &env, &data, action);
        self.stream.publish(kind, &data, &env);
    }

    /// Current wall clock.
    pub fn now(&self) -> u64 {
        (self.clock)()
    }

    fn lock(&self) -> MutexGuard<'_, Core> {
        self.core.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn flush(&self, out: Vec<Outbound>, actor: &str) {
        let now = self.now();
        for o in out {
            match o {
                Outbound::Hook(kind, data, action) => {
                    self.emit(kind, data, action);
                }
                Outbound::Audit(action, target, detail) => {
                    self.audit.record(now, actor, &action, &target, &detail)
                }
            }
        }
    }

    /// Records an audit entry.
    pub fn audit(&self, actor: &str, action: &str, target: &str, detail: &str) {
        self.audit.record(self.now(), actor, action, target, detail);
    }

    // ---------------------------------------------------------------- telemetry

    fn new_match(&self, core: &mut Core, id: &str, now: u64) -> Result<(), ApiError> {
        if core.matches.contains_key(id) {
            return Ok(());
        }
        if !valid_match_id(id) {
            return Err(ApiError::new(
                400,
                "invalid_match_id",
                "match ids are 1 to 128 characters of A-Z a-z 0-9 - _ . :",
            ));
        }
        if core.matches.len() >= self.config.server.max_matches {
            return Err(ApiError::new(
                503,
                "too_many_matches",
                format!(
                    "{} matches are live; end some or raise server.max_matches",
                    core.matches.len()
                ),
            ));
        }
        let mut engine = Engine::new(self.config.engine.clone());
        engine.set_population(core.population.clone());
        core.matches.insert(
            id.to_string(),
            MatchState {
                engine,
                last_event_ms: 0,
                last_active_ms: now,
            },
        );
        self.metrics.set_matches(core.matches.len());
        Ok(())
    }

    /// Feeds raw flags to the global ledger, one verdict per player.
    fn judge(
        &self,
        core: &mut Core,
        flags: Vec<Flag>,
        match_id: Option<&str>,
        now: u64,
        out: &mut Vec<Outbound>,
    ) -> Vec<Verdict> {
        let mut by: BTreeMap<PlayerId, Vec<Flag>> = BTreeMap::new();
        for f in flags {
            self.metrics.add_flag(&f.rule);
            by.entry(f.player).or_default().push(f);
        }
        let mut verdicts = Vec::with_capacity(by.len());
        for (p, fl) in by {
            let mut v = core.ledger.record(p, now, fl);
            self.cap_client_only(core, &mut v, now);
            self.after_verdict(core, &v, match_id, now, out);
            verdicts.push(v);
        }
        verdicts
    }

    /// Client signals are hints: a verdict whose evidence comes only from
    /// `client.*` rules (heartbeat problems, tamper signals, guard signals)
    /// is capped at `review`, unless a rule of a signal type listed in
    /// `guard.strong` contributes.
    fn cap_client_only(&self, core: &Core, v: &mut Verdict, now: u64) {
        if v.action <= Action::Review {
            return;
        }
        let strong: Vec<String> = self
            .config
            .guard
            .strong
            .iter()
            .filter_map(|t| crate::guard::signal_type(t).map(|x| x.0.to_string()))
            .collect();
        let report = core.ledger.report(v.player, now);
        let decisive = report
            .rules
            .iter()
            .filter(|(r, e)| e.llr >= 0.5 && (!r.starts_with("client.") || strong.contains(r)))
            .count();
        if decisive == 0 {
            v.action = Action::Review;
            v.reason = format!(
                "review (capped: client signals alone never enforce): {}",
                v.reason
            );
        }
    }

    fn after_verdict(
        &self,
        core: &mut Core,
        v: &Verdict,
        match_id: Option<&str>,
        now: u64,
        out: &mut Vec<Outbound>,
    ) {
        self.metrics.add_verdict(action_name(v.action));
        let h = core.history.entry(v.player).or_default();
        h.push_back(v.clone());
        while h.len() > self.config.server.verdict_history {
            h.pop_front();
        }
        out.push(Outbound::Hook(
            EVENT_VERDICT,
            serde_json::to_value(VerdictData {
                match_id: match_id.map(String::from),
                verdict: v.clone(),
            })
            .unwrap_or(Value::Null),
            Some(v.action),
        ));
        self.auto_ban(core, v, match_id, now, out);
        let poll_min = self.config.server.min_poll_action;
        let threshold = poll_min.min(Action::Kick);
        if v.action < threshold {
            return;
        }
        let fresh = match core.last_decision.get(&v.player) {
            Some((a, at)) => {
                v.action > *a || now.saturating_sub(*at) >= self.config.server.action_cooldown_ms
            }
            None => true,
        };
        if !fresh {
            return;
        }
        core.last_decision.insert(v.player, (v.action, now));
        let item = ActionItem {
            id: core.next_action_id,
            player: v.player,
            action: v.action,
            reason: v.reason.clone(),
            match_id: match_id.map(String::from),
            at_ms: now,
        };
        core.next_action_id += 1;
        if v.action >= poll_min {
            core.actions.push_back(item.clone());
            while core.actions.len() > self.config.server.action_queue {
                core.actions.pop_front();
            }
        }
        if v.action >= Action::Kick {
            out.push(Outbound::Audit(
                format!("enforce.{}", action_name(v.action)),
                format!("player:{}", v.player),
                v.reason.clone(),
            ));
            out.push(Outbound::Hook(
                EVENT_ACTION,
                serde_json::to_value(&item).unwrap_or(Value::Null),
                Some(v.action),
            ));
        }
    }

    fn run_event(
        &self,
        core: &mut Core,
        match_id: &str,
        ev: &Event,
        now: u64,
        out: &mut Vec<Outbound>,
    ) -> Vec<Verdict> {
        let pc = self.config.engine.population.clone();
        let is_end = matches!(ev, Event::MatchEnd(_));
        let Some(m) = core.matches.get_mut(match_id) else {
            return Vec::new();
        };
        m.last_event_ms = m.last_event_ms.max(ev.server_time_ms());
        m.last_active_ms = now;
        let flags = if is_end {
            // Give the match engine the global standing of its players so
            // the end of match analysis (and baseline learning) sees it.
            for id in m.engine.player_ids() {
                if let Some(pt) = core.ledger.players.get(&id) {
                    m.engine.ledger_mut().players.insert(id, pt.clone());
                }
            }
            m.engine.set_population(core.population.clone());
            m.engine.detect(ev)
        } else {
            m.engine.detect(ev)
        };
        let reports = if is_end {
            m.engine.match_reports().to_vec()
        } else {
            Vec::new()
        };
        let flagged: Vec<PlayerId> = flags.iter().map(|f| f.player).collect();
        let verdicts = self.judge(core, flags, Some(match_id), now, out);
        if is_end && pc.enabled {
            for r in &reports {
                let p = core.ledger.report(r.player, now).probability;
                if !flagged.contains(&r.player) && p <= pc.max_probability_to_learn {
                    core.population.observe_all(r.bracket, &r.features);
                }
            }
        }
        verdicts
    }

    /// `POST /v1/matches/{match_id}/events`.
    ///
    /// # Errors
    /// Batch too large, bad match id, too many matches.
    pub fn ingest(
        &self,
        match_id: &str,
        events: &[Event],
        actor: &str,
    ) -> Result<EventsResponse, ApiError> {
        if events.len() > self.config.server.max_events_per_batch {
            return Err(ApiError::new(
                413,
                "batch_too_large",
                format!(
                    "{} events in one batch, the limit is {}",
                    events.len(),
                    self.config.server.max_events_per_batch
                ),
            ));
        }
        let started = std::time::Instant::now();
        let now = self.now();
        let mut out = Vec::new();
        let verdicts = {
            let mut core = self.lock();
            self.new_match(&mut core, match_id, now)?;
            let mut verdicts = Vec::new();
            for ev in events {
                verdicts.extend(self.run_event(&mut core, match_id, ev, now, &mut out));
            }
            verdicts
        };
        self.metrics.add_events(events.len() as u64);
        self.metrics.observe_ingest(started.elapsed().as_secs_f64());
        self.flush(out, actor);
        Ok(EventsResponse {
            accepted: events.len(),
            verdicts,
        })
    }

    /// `PUT /v1/matches/{match_id}/world`.
    ///
    /// # Errors
    /// Bad match id, too many matches.
    pub fn set_world(&self, match_id: &str, world: World) -> Result<(), ApiError> {
        let now = self.now();
        let mut core = self.lock();
        self.new_match(&mut core, match_id, now)?;
        if let Some(m) = core.matches.get_mut(match_id) {
            m.engine.set_world(world);
            m.last_active_ms = now;
        }
        Ok(())
    }

    /// `POST /v1/matches/{match_id}/end`.
    ///
    /// # Errors
    /// Unknown match.
    pub fn end_match(&self, match_id: &str, actor: &str) -> Result<EndResponse, ApiError> {
        let now = self.now();
        let mut out = Vec::new();
        let resp = {
            let mut core = self.lock();
            let t = match core.matches.get(match_id) {
                Some(m) => m.last_event_ms,
                None => {
                    return Err(ApiError::new(
                        404,
                        "unknown_match",
                        format!("match '{match_id}' is not live"),
                    ))
                }
            };
            let ev = Event::MatchEnd(MatchEnd { server_time_ms: t });
            let verdicts = self.run_event(&mut core, match_id, &ev, now, &mut out);
            let reports = core
                .matches
                .remove(match_id)
                .map(|m| m.engine.match_reports().to_vec())
                .unwrap_or_default();
            self.metrics.set_matches(core.matches.len());
            EndResponse { reports, verdicts }
        };
        self.metrics.add_events(1);
        self.flush(out, actor);
        Ok(resp)
    }

    /// `GET /v1/actions`.
    pub fn actions(&self, since: u64, limit: usize) -> ActionsResponse {
        let core = self.lock();
        let actions: Vec<ActionItem> = core
            .actions
            .iter()
            .filter(|a| a.id > since)
            .take(limit.clamp(1, 1000))
            .cloned()
            .collect();
        let cursor = actions.last().map(|a| a.id).unwrap_or(since);
        ActionsResponse { actions, cursor }
    }

    // ---------------------------------------------------------------- queries

    /// `GET /v1/players/{player}/trust`.
    pub fn trust(&self, player: PlayerId) -> TrustReport {
        let now = self.now();
        self.lock().ledger.report(player, now)
    }

    /// `GET /v1/players/{player}/verdicts`, newest first.
    pub fn verdicts(&self, player: PlayerId, limit: usize) -> VerdictsResponse {
        let core = self.lock();
        let verdicts = core
            .history
            .get(&player)
            .map(|h| h.iter().rev().take(limit.max(1)).cloned().collect())
            .unwrap_or_default();
        VerdictsResponse { verdicts }
    }

    /// `GET /v1/players/{player}/evidence`.
    pub fn evidence(&self, player: PlayerId) -> EvidenceBundle {
        let now = self.now();
        self.lock().ledger.bundle(player, now, None)
    }

    fn clear_locked(core: &mut Core, player: PlayerId) -> u64 {
        let had = core
            .ledger
            .players
            .get(&player)
            .map(|p| p.total_flags)
            .unwrap_or(0);
        core.ledger.clear(player);
        core.history.remove(&player);
        core.last_decision.remove(&player);
        core.signals.remove(&player);
        core.evasion_flagged.remove(&player);
        for m in core.matches.values_mut() {
            m.engine.ledger_mut().clear(player);
        }
        core.client_engine.ledger_mut().clear(player);
        had
    }

    /// `POST /v1/players/{player}/clear`: appeal granted.
    pub fn clear(&self, player: PlayerId, actor: &str) {
        let had = Self::clear_locked(&mut self.lock(), player);
        if let Err(e) = self.storage.delete_player(player) {
            eprintln!("valkyr: {e}");
        }
        self.audit(
            actor,
            "player.clear",
            &format!("player:{player}"),
            &format!("appeal granted, {had} flag(s) cleared"),
        );
    }

    /// `GET /v1/health`.
    pub fn health(&self) -> Health {
        let core = self.lock();
        Health {
            status: "ok".into(),
            version: crate::VERSION.into(),
            matches: core.matches.len(),
            players: core.ledger.players.len(),
        }
    }

    // ---------------------------------------------------------------- sessions

    /// `POST /v1/sessions`.
    ///
    /// # Errors
    /// Rejected hello, too many sessions, random generator failure.
    pub fn open_session(&self, req: &SessionRequest) -> Result<SessionResponse, ApiError> {
        let now = self.now();
        let mut core = self.lock();
        if core.sessions.len() >= self.config.server.max_sessions {
            Self::evict_sessions(&mut core, now, self.config.server.session_idle_secs);
            if core.sessions.len() >= self.config.server.max_sessions {
                return Err(ApiError::new(
                    503,
                    "too_many_sessions",
                    "the session table is full",
                ));
            }
        }
        let mut verifier = SessionVerifier::new(&req.hello, self.verifier_config.clone(), now)
            .map_err(|p| ApiError::new(400, "hello_rejected", p.explain()))?;
        let challenge = verifier
            .issue_challenge(now)
            .map_err(|e| ApiError::new(500, "random_unavailable", e.to_string()))?;
        let id = verifier.session_id().to_string();
        core.sessions.insert(
            id.clone(),
            SessionState {
                player: req.player,
                verifier,
                last_active_ms: now,
            },
        );
        self.metrics.set_sessions(core.sessions.len());
        Ok(SessionResponse {
            session_id: id,
            challenge,
        })
    }

    /// `POST /v1/sessions/{session_id}/heartbeat`.
    ///
    /// # Errors
    /// Unknown session, random generator failure.
    pub fn heartbeat(
        &self,
        session_id: &str,
        req: &HeartbeatRequest,
        actor: &str,
    ) -> Result<HeartbeatResponse, ApiError> {
        let now = self.now();
        let mut out = Vec::new();
        let resp = {
            let mut core = self.lock();
            let s = core.sessions.get_mut(session_id).ok_or_else(|| {
                ApiError::new(
                    404,
                    "unknown_session",
                    "no such session (expired or never opened)",
                )
            })?;
            let report = s.verifier.verify(&req.heartbeat, now);
            s.last_active_ms = now;
            let player = s.player;
            let challenge = s
                .verifier
                .issue_challenge(now)
                .map_err(|e| ApiError::new(500, "random_unavailable", e.to_string()))?;
            if !report.problems.is_empty() || !report.raised_signals.is_empty() {
                let ev = Event::Client(ClientReport {
                    player,
                    server_time_ms: now,
                    problems: report.problems.iter().map(|p| p.explain()).collect(),
                    signals: report.raised_signals.clone(),
                });
                let flags = core.client_engine.detect(&ev);
                self.metrics.add_events(1);
                self.judge(&mut core, flags, None, now, &mut out);
            }
            HeartbeatResponse { report, challenge }
        };
        self.flush(out, actor);
        Ok(resp)
    }

    fn evict_sessions(core: &mut Core, now: u64, idle_secs: u64) {
        let idle = idle_secs.saturating_mul(1000);
        core.sessions
            .retain(|_, s| now.saturating_sub(s.last_active_ms) <= idle);
    }

    // ---------------------------------------------------------------- review

    /// `POST /v1/review/jurors`.
    ///
    /// # Errors
    /// Weight outside 0..1.
    pub fn add_juror(&self, req: &JurorRequest, actor: &str) -> Result<(), ApiError> {
        if !req.weight.is_finite() || !(0.0..=1.0).contains(&req.weight) {
            return Err(ApiError::bad_request("weight must be between 0 and 1"));
        }
        self.lock().review.add_juror(req.id, req.weight);
        self.audit(
            actor,
            "review.juror",
            &format!("juror:{}", req.id),
            &format!("weight {}", req.weight),
        );
        Ok(())
    }

    /// `POST /v1/review/cases`.
    ///
    /// # Errors
    /// No eligible juror.
    pub fn open_case(&self, req: &CaseRequest, actor: &str) -> Result<CaseCreated, ApiError> {
        let now = self.now();
        let created = {
            let mut core = self.lock();
            let bundle = core.ledger.bundle(req.player, now, None);
            let id = core.review.open_case(
                req.player,
                &format!("valkyr-evidence:{}:{now}", req.player),
                now,
                req.gold,
            );
            match core
                .review
                .assign(id, &req.exclusions, self.config.review.seed)
            {
                Ok(assigned) => {
                    core.evidence.insert(id, bundle);
                    CaseCreated {
                        case_id: id,
                        assigned,
                    }
                }
                Err(e) => {
                    core.review.cases.remove(&id);
                    return Err(e.into());
                }
            }
        };
        self.audit(
            actor,
            "review.open",
            &format!("case:{}", created.case_id),
            &format!(
                "suspect {}, jurors {:?}{}",
                req.player,
                created.assigned,
                if req.gold.is_some() {
                    ", gold case"
                } else {
                    ""
                }
            ),
        );
        Ok(created)
    }

    /// `GET /v1/review/cases`. `juror = None` lists every case.
    pub fn list_cases(&self, juror: Option<u64>) -> CaseList {
        let core = self.lock();
        let mut cases: Vec<CaseSummary> = core
            .review
            .cases
            .values()
            .filter(|c| juror.is_none_or_assigned(c))
            .map(|c| CaseSummary {
                id: c.id,
                suspect: c.suspect,
                opened_ms: c.opened_ms,
                status: if c.is_open() {
                    CaseStatus::Open
                } else {
                    CaseStatus::Closed
                },
                voted: juror.map(|j| c.votes.iter().any(|v| v.juror == j)),
            })
            .collect();
        cases.reverse();
        CaseList { cases }
    }

    /// `GET /v1/review/cases/{id}`. With a juror, the juror must be assigned.
    ///
    /// # Errors
    /// Unknown case, juror not assigned.
    pub fn get_case(&self, id: u64, juror: Option<u64>) -> Result<CaseDetail, ApiError> {
        let core = self.lock();
        let c = core.review.case(id).ok_or(ReviewError::UnknownCase(id))?;
        if let Some(j) = juror {
            if !c.assigned.contains(&j) {
                return Err(ReviewError::NotAssigned { case: id, juror: j }.into());
            }
        }
        let evidence = core
            .evidence
            .get(&id)
            .cloned()
            .unwrap_or_else(|| core.ledger.bundle(c.suspect, c.opened_ms, None));
        Ok(CaseDetail {
            case: CaseView {
                id: c.id,
                suspect: c.suspect,
                opened_ms: c.opened_ms,
                status: if c.is_open() {
                    CaseStatus::Open
                } else {
                    CaseStatus::Closed
                },
                outcome: c.outcome.clone(),
            },
            evidence,
        })
    }

    /// `POST /v1/review/cases/{id}/votes`.
    ///
    /// # Errors
    /// Unknown or closed case, juror not assigned, second vote.
    pub fn vote(
        &self,
        id: u64,
        juror: u64,
        choice: VoteChoice,
        actor: &str,
    ) -> Result<(), ApiError> {
        let now = self.now();
        self.lock().review.vote(id, juror, choice.into(), now)?;
        // The choice itself stays out of the audit log while the case is open.
        self.audit(
            actor,
            "review.vote",
            &format!("case:{id}"),
            &format!("juror {juror}"),
        );
        Ok(())
    }

    /// `POST /v1/review/cases/{id}/close`.
    ///
    /// # Errors
    /// Unknown or closed case, not enough votes.
    pub fn close_case(
        &self,
        id: u64,
        actor: &str,
    ) -> Result<valkyr_core::review::CaseOutcome, ApiError> {
        let now = self.now();
        let (outcome, suspect) = {
            let mut core = self.lock();
            let outcome = core.review.close(id, now)?;
            let suspect = core.review.case(id).map(|c| c.suspect).unwrap_or(0);
            (outcome, suspect)
        };
        self.audit(
            actor,
            "review.close",
            &format!("case:{id}"),
            &format!("suspect {suspect}: {:?}", outcome.decision),
        );
        self.emit(
            EVENT_REVIEW_CLOSED,
            serde_json::to_value(ReviewClosedData {
                case_id: id,
                suspect,
                outcome: outcome.clone(),
            })
            .unwrap_or(Value::Null),
            None,
        );
        Ok(outcome)
    }

    /// `GET /v1/review/collusion`.
    pub fn collusion(&self) -> CollusionResponse {
        CollusionResponse {
            pairs: self
                .lock()
                .review
                .collusion_report(self.config.review.collusion_min_shared),
        }
    }

    // ---------------------------------------------------------------- upkeep

    /// Drops idle matches and sessions. Returns how many matches were
    /// dropped.
    pub fn evict_idle(&self) -> usize {
        let now = self.now();
        let mut core = self.lock();
        let idle = self.config.server.match_idle_secs.saturating_mul(1000);
        let before = core.matches.len();
        core.matches
            .retain(|_, m| now.saturating_sub(m.last_active_ms) <= idle);
        Self::evict_sessions(&mut core, now, self.config.server.session_idle_secs);
        self.metrics.set_matches(core.matches.len());
        self.metrics.set_sessions(core.sessions.len());
        before - core.matches.len()
    }

    /// Saves the trust ledger and verdict history, moderation records,
    /// account links, population baselines, review board and the other
    /// counters to the `[storage]` backend. Only changed rows are written.
    ///
    /// # Errors
    /// Storage failures.
    pub fn save_state(&self) -> Result<(), String> {
        let snap = {
            let core = self.lock();
            let enc = |r: serde_json::Result<String>| r.map_err(|e| e.to_string());
            let mut documents = BTreeMap::new();
            documents.insert(
                "population".into(),
                enc(serde_json::to_string(&core.population))?,
            );
            documents.insert(
                "review".into(),
                enc(serde_json::to_string(&ReviewFileRef {
                    board: &core.review,
                    evidence: &core.evidence,
                }))?,
            );
            documents.insert(
                "meta".into(),
                enc(serde_json::to_string(&MetaFile {
                    next_action_id: core.next_action_id,
                }))?,
            );
            documents.insert(
                "guard".into(),
                enc(serde_json::to_string(&GuardFileRef {
                    seqs: &core.guard_seq,
                }))?,
            );
            Snapshot {
                trust: core.ledger.players.clone(),
                history: core
                    .history
                    .iter()
                    .map(|(p, h)| (*p, h.iter().cloned().collect()))
                    .collect(),
                moderation: core.bans.clone(),
                links: core.linker.as_ref().map(|l| LinkState {
                    tokens: l.tokens.clone(),
                    by_account: l.by_account.clone(),
                    last_seen: l.last_seen.clone(),
                }),
                documents,
            }
        };
        let mut snap = snap;
        let idem = self.idempotency.to_json().map_err(|e| e.to_string())?;
        snap.documents.insert(
            "idempotency".into(),
            String::from_utf8_lossy(&idem).into_owned(),
        );
        self.storage
            .save(&snap, self.now())
            .map_err(|e| e.to_string())
    }
}

#[derive(Serialize)]
struct GuardFileRef<'a> {
    seqs: &'a BTreeMap<String, u64>,
}

#[derive(Serialize)]
struct ReviewFileRef<'a> {
    board: &'a ReviewBoard,
    evidence: &'a BTreeMap<u64, EvidenceBundle>,
}

trait JurorFilter {
    fn is_none_or_assigned(&self, c: &valkyr_core::review::Case) -> bool;
}

impl JurorFilter for Option<u64> {
    fn is_none_or_assigned(&self, c: &valkyr_core::review::Case) -> bool {
        match self {
            None => true,
            Some(j) => c.assigned.contains(j),
        }
    }
}

/// Snake case name of an action.
pub fn action_name(a: Action) -> &'static str {
    match a {
        Action::None => "none",
        Action::Log => "log",
        Action::Review => "review",
        Action::ShadowQueue => "shadow_queue",
        Action::Kick => "kick",
        Action::Restrict => "restrict",
        Action::Ban => "ban",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_ids() {
        assert!(valid_match_id("eu-1_match.42:a"));
        assert!(!valid_match_id(""));
        assert!(!valid_match_id("a/b"));
        assert!(!valid_match_id(&"a".repeat(129)));
    }

    #[test]
    fn action_names_match_serde() {
        for a in [
            Action::None,
            Action::Log,
            Action::Review,
            Action::ShadowQueue,
            Action::Kick,
            Action::Restrict,
            Action::Ban,
        ] {
            assert_eq!(
                serde_json::to_value(a).unwrap(),
                Value::String(action_name(a).into())
            );
        }
    }
}
