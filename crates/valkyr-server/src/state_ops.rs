//! Moderation, ban waves, appeals, account links, player standing and
//! guard signals: the operations behind the `/v1/bans`, `/v1/appeals`,
//! `/v1/warnings`, `/v1/kicks`, `/v1/waves`, `/v1/links`,
//! `/v1/players/{player}/standing` and `/v1/guard/signals` endpoints.

use super::*;
use crate::config::{AutoBan, WaveMode};
use crate::moderation::{evasion_risk, scope_applies, valid_scope};
use crate::webhook::{
    EVENT_APPEAL_DECIDED, EVENT_APPEAL_FILED, EVENT_BAN_ACTIVATED, EVENT_BAN_CREATED,
    EVENT_BAN_EXPIRED, EVENT_BAN_REVOKED, EVENT_BAN_UPDATED, EVENT_GUARD_SIGNAL, EVENT_KICK,
    EVENT_WARNING, EVENT_WAVE_EXECUTED,
};
use valkyr_core::{Category, Flag};

/// Guard signals kept per player for ban evidence.
const SIGNALS_KEPT: usize = 100;
/// `account.ban_evasion` is recorded at most once per player in this time.
const EVASION_FLAG_EVERY_MS: u64 = 3_600_000;
/// Linker retention and idempotency pruning interval.
const PRUNE_EVERY_MS: u64 = 60_000;

fn hook<T: Serialize>(kind: &'static str, v: &T) -> Outbound {
    Outbound::Hook(kind, serde_json::to_value(v).unwrap_or(Value::Null), None)
}

fn audit(action: &str, target: String, detail: String) -> Outbound {
    Outbound::Audit(action.to_string(), target, detail)
}

fn kind_name(k: BanKind) -> &'static str {
    match k {
        BanKind::Shadow => "shadow",
        BanKind::Temporary => "temporary",
        BanKind::Permanent => "permanent",
    }
}

fn status_name(s: BanStatus) -> &'static str {
    match s {
        BanStatus::Queued => "queued",
        BanStatus::Active => "active",
        BanStatus::Expired => "expired",
        BanStatus::Revoked => "revoked",
    }
}

/// Parses a ban status query value.
///
/// # Errors
/// Unknown status.
pub fn parse_status(s: &str) -> Result<BanStatus, ApiError> {
    match s {
        "queued" => Ok(BanStatus::Queued),
        "active" => Ok(BanStatus::Active),
        "expired" => Ok(BanStatus::Expired),
        "revoked" => Ok(BanStatus::Revoked),
        _ => Err(ApiError::bad_request(
            "status must be queued, active, expired or revoked",
        )),
    }
}

/// Parses an appeal status query value.
///
/// # Errors
/// Unknown status.
pub fn parse_appeal_status(s: &str) -> Result<AppealStatus, ApiError> {
    match s {
        "open" => Ok(AppealStatus::Open),
        "upheld" => Ok(AppealStatus::Upheld),
        "overturned" => Ok(AppealStatus::Overturned),
        "reduced" => Ok(AppealStatus::Reduced),
        _ => Err(ApiError::bad_request(
            "status must be open, upheld, overturned or reduced",
        )),
    }
}

fn check_text(field: &str, s: &str, max: usize) -> Result<(), ApiError> {
    if s.trim().is_empty() {
        return Err(ApiError::bad_request(format!("{field} must not be empty")));
    }
    if s.chars().count() > max {
        return Err(ApiError::bad_request(format!(
            "{field} is longer than {max} characters"
        )));
    }
    Ok(())
}

fn check_scope(s: &str) -> Result<(), ApiError> {
    if valid_scope(s) {
        Ok(())
    } else {
        Err(ApiError::new(
            400,
            "invalid_scope",
            format!("scope '{s}' is not global, game:<id>, server:<id> or league:<id>"),
        ))
    }
}

fn check_match(m: &Option<String>) -> Result<(), ApiError> {
    match m {
        Some(id) if !valid_match_id(id) => Err(ApiError::new(
            400,
            "invalid_match_id",
            "match ids are 1 to 128 characters of A-Z a-z 0-9 - _ . :",
        )),
        _ => Ok(()),
    }
}

fn random_below(max: u64) -> u64 {
    if max == 0 {
        return 0;
    }
    let mut b = [0u8; 8];
    if getrandom::getrandom(&mut b).is_err() {
        return 0;
    }
    u64::from_le_bytes(b) % (max + 1)
}

impl App {
    fn push_action(
        &self,
        core: &mut Core,
        player: PlayerId,
        action: Action,
        reason: String,
        match_id: Option<String>,
        now: u64,
    ) -> ActionItem {
        let item = ActionItem {
            id: core.next_action_id,
            player,
            action,
            reason,
            match_id,
            at_ms: now,
        };
        core.next_action_id += 1;
        if action >= self.config.server.min_poll_action {
            core.actions.push_back(item.clone());
            while core.actions.len() > self.config.server.action_queue {
                core.actions.pop_front();
            }
        }
        item
    }

    /// Puts an active ban on the polling queue (ban, restrict for a
    /// temporary ban, shadow_queue for a shadow ban).
    fn enforce_ban(&self, core: &mut Core, b: &Ban, now: u64) {
        let action = match b.kind {
            BanKind::Permanent => Action::Ban,
            BanKind::Temporary => Action::Restrict,
            BanKind::Shadow => Action::ShadowQueue,
        };
        self.push_action(
            core,
            b.player,
            action,
            format!(
                "ban {} ({}, {}): {}",
                b.id,
                kind_name(b.kind),
                b.scope,
                b.reason
            ),
            b.match_id.clone(),
            now,
        );
    }

    fn next_activation(&self, core: &mut Core, now: u64) -> u64 {
        let b = &self.config.bans;
        let jitter = random_below(b.wave_jitter_secs.saturating_mul(1000));
        match b.wave_mode {
            WaveMode::Interval => match core.bans.next_wave_ms {
                Some(t) if t > now => t,
                _ => {
                    let t = now
                        .saturating_add(b.wave_interval_secs.saturating_mul(1000))
                        .saturating_add(jitter);
                    core.bans.next_wave_ms = Some(t);
                    t
                }
            },
            WaveMode::Delay => now
                .saturating_add(b.wave_delay_secs.saturating_mul(1000))
                .saturating_add(jitter),
            WaveMode::Off => now,
        }
    }

    fn snapshot_evidence(
        &self,
        core: &Core,
        player: PlayerId,
        replay_ids: &[String],
        scores: &BTreeMap<String, f64>,
        now: u64,
    ) -> BanEvidence {
        let bundle = core.ledger.bundle(player, now, None);
        let mut model_scores = scores.clone();
        model_scores.insert("trust_probability".into(), bundle.report.probability);
        BanEvidence {
            flags: bundle.flags,
            signals: core
                .signals
                .get(&player)
                .map(|q| q.iter().cloned().collect())
                .unwrap_or_default(),
            replay_ids: replay_ids.to_vec(),
            model_scores,
            trust: bundle.report,
        }
    }

    fn create_ban_locked(
        &self,
        core: &mut Core,
        req: &BanRequest,
        source: BanSource,
        actor: &str,
        now: u64,
        out: &mut Vec<Outbound>,
    ) -> Ban {
        let evidence =
            self.snapshot_evidence(core, req.player, &req.replay_ids, &req.model_scores, now);
        let queued = req.wave && self.config.bans.wave_mode != WaveMode::Off;
        let activates_ms = queued.then(|| self.next_activation(core, now));
        let id = core.bans.ban_id();
        core.bans.bans.insert(
            id,
            Ban {
                id,
                player: req.player,
                kind: req.kind,
                scope: req.scope.clone(),
                reason: req.reason.clone(),
                status: BanStatus::Queued,
                source,
                created_by: actor.to_string(),
                created_ms: now,
                activates_ms,
                started_ms: None,
                duration_secs: req.duration_secs.filter(|_| req.kind == BanKind::Temporary),
                expires_ms: None,
                wave_id: None,
                ended_ms: None,
                end_reason: None,
                match_id: req.match_id.clone(),
                evidence: Some(evidence),
            },
        );
        let activated = if queued {
            None
        } else {
            core.bans.activate(id, now, None)
        };
        let ban = match activated {
            Some(b) => {
                self.enforce_ban(core, &b, now);
                b
            }
            None => core.bans.bans[&id].clone(),
        };
        out.push(audit(
            "ban.create",
            format!("player:{}", ban.player),
            format!(
                "ban {} {} {} {}: {}",
                id,
                kind_name(ban.kind),
                ban.scope,
                status_name(ban.status),
                ban.reason
            ),
        ));
        out.push(hook(EVENT_BAN_CREATED, &ban.summary()));
        ban
    }

    /// Creates a ban for a policy decision, capped by `bans.auto`.
    pub(super) fn auto_ban(
        &self,
        core: &mut Core,
        v: &Verdict,
        match_id: Option<&str>,
        now: u64,
        out: &mut Vec<Outbound>,
    ) {
        let b = &self.config.bans;
        let desired = match v.action {
            Action::Ban => BanKind::Permanent,
            Action::Restrict => BanKind::Temporary,
            Action::ShadowQueue if b.auto_shadow => BanKind::Shadow,
            _ => return,
        };
        let cap = match b.auto {
            AutoBan::Off => return,
            AutoBan::Shadow => BanKind::Shadow,
            AutoBan::Temporary => BanKind::Temporary,
            AutoBan::Permanent => BanKind::Permanent,
        };
        let kind = desired.min(cap);
        if core
            .bans
            .strongest_pending(v.player, &b.auto_scope)
            .is_some_and(|k| k >= kind)
        {
            return;
        }
        let duration = (kind == BanKind::Temporary).then(|| {
            if b.auto_duration_secs > 0 {
                b.auto_duration_secs
            } else {
                self.config
                    .engine
                    .trust
                    .policy
                    .restrict_minutes
                    .max(1)
                    .saturating_mul(60)
            }
        });
        let req = BanRequest {
            player: v.player,
            kind,
            scope: b.auto_scope.clone(),
            reason: v.reason.clone(),
            duration_secs: duration,
            wave: true,
            replay_ids: Vec::new(),
            model_scores: BTreeMap::new(),
            match_id: match_id.map(String::from),
        };
        self.create_ban_locked(core, &req, BanSource::Policy, "policy", now, out);
    }

    fn run_wave_locked(
        &self,
        core: &mut Core,
        ids: Vec<u64>,
        trigger: WaveTrigger,
        now: u64,
        out: &mut Vec<Outbound>,
    ) -> Wave {
        let wave = core.bans.add_wave(Wave {
            id: 0,
            executed_ms: now,
            trigger,
            bans: ids.clone(),
        });
        for id in &ids {
            if let Some(b) = core.bans.activate(*id, now, Some(wave.id)) {
                self.enforce_ban(core, &b, now);
                out.push(hook(EVENT_BAN_ACTIVATED, &b.summary()));
            }
        }
        if self.config.bans.wave_mode == WaveMode::Interval
            && core.bans.next_wave_ms.is_some_and(|t| t <= now)
        {
            core.bans.next_wave_ms = None;
        }
        out.push(audit(
            "wave.run",
            format!("wave:{}", wave.id),
            format!(
                "{} ban(s) activated ({})",
                ids.len(),
                match trigger {
                    WaveTrigger::Schedule => "schedule",
                    WaveTrigger::Manual => "manual",
                }
            ),
        ));
        out.push(hook(EVENT_WAVE_EXECUTED, &wave));
        wave
    }

    fn maintain_locked(&self, core: &mut Core, now: u64, out: &mut Vec<Outbound>) {
        for b in core.bans.expire(now) {
            out.push(audit(
                "ban.expire",
                format!("player:{}", b.player),
                format!("ban {} ran out", b.id),
            ));
            out.push(hook(EVENT_BAN_EXPIRED, &b));
        }
        let due = core.bans.due(now, false);
        if !due.is_empty() {
            self.run_wave_locked(core, due, WaveTrigger::Schedule, now, out);
        }
        if now.saturating_sub(core.last_prune_ms) >= PRUNE_EVERY_MS {
            core.last_prune_ms = now;
            let retention = self.config.links.retention_days.saturating_mul(86_400_000);
            if let Some(l) = core.linker.as_mut() {
                let gone = l.prune(now, retention);
                if !gone.is_empty() {
                    out.push(audit(
                        "link.prune",
                        "links".into(),
                        format!("{} account(s) past retention forgotten", gone.len()),
                    ));
                }
            }
            core.evasion_flagged
                .retain(|_, t| now.saturating_sub(*t) < EVASION_FLAG_EVERY_MS);
            self.idempotency.prune(
                now,
                self.config.server.idempotency_ttl_secs.saturating_mul(1000),
            );
        }
    }

    /// Expires temporary bans, runs due ban waves and applies retention
    /// limits. Called by the upkeep thread every second and before every
    /// ban query.
    pub fn maintain(&self) {
        let now = self.now();
        let mut out = Vec::new();
        {
            let mut core = self.lock();
            self.maintain_locked(&mut core, now, &mut out);
        }
        self.flush(out, "system");
    }

    // ------------------------------------------------------------ bans

    /// `POST /v1/bans`.
    ///
    /// # Errors
    /// Invalid scope, reason, duration or evidence fields.
    pub fn create_ban(&self, req: &BanRequest, actor: &str) -> Result<Ban, ApiError> {
        check_scope(&req.scope)?;
        check_text("reason", &req.reason, 1000)?;
        check_match(&req.match_id)?;
        match (req.kind, req.duration_secs) {
            (BanKind::Temporary, Some(d)) if d > 0 => {}
            (BanKind::Temporary, _) => {
                return Err(ApiError::bad_request(
                    "temporary bans need duration_secs > 0",
                ))
            }
            (_, Some(_)) => {
                return Err(ApiError::bad_request(
                    "duration_secs is only valid for temporary bans",
                ))
            }
            _ => {}
        }
        if req.replay_ids.len() > 32 || req.replay_ids.iter().any(|r| r.is_empty() || r.len() > 256)
        {
            return Err(ApiError::bad_request(
                "at most 32 replay_ids of 1 to 256 characters",
            ));
        }
        if req.model_scores.len() > 32 || req.model_scores.values().any(|v| !v.is_finite()) {
            return Err(ApiError::bad_request("at most 32 finite model_scores"));
        }
        let now = self.now();
        let mut out = Vec::new();
        let ban = {
            let mut core = self.lock();
            self.maintain_locked(&mut core, now, &mut out);
            self.create_ban_locked(&mut core, req, BanSource::Manual, actor, now, &mut out)
        };
        self.flush(out, actor);
        Ok(ban)
    }

    /// `GET /v1/bans`, newest first, without evidence.
    pub fn list_bans(
        &self,
        player: Option<PlayerId>,
        scopes: &[String],
        status: Option<BanStatus>,
        limit: usize,
    ) -> BanList {
        self.maintain();
        let core = self.lock();
        BanList {
            bans: core
                .bans
                .bans
                .values()
                .rev()
                .filter(|b| player.is_none_or_is(b.player))
                .filter(|b| scopes.is_empty() || scope_applies(&b.scope, scopes))
                .filter(|b| status.is_none_or_is(b.status))
                .take(limit.clamp(1, 1000))
                .map(Ban::summary)
                .collect(),
        }
    }

    /// `GET /v1/bans/{ban_id}` with evidence.
    ///
    /// # Errors
    /// Unknown ban.
    pub fn get_ban(&self, id: u64) -> Result<Ban, ApiError> {
        self.maintain();
        self.lock()
            .bans
            .bans
            .get(&id)
            .cloned()
            .ok_or_else(|| unknown_ban(id))
    }

    /// `DELETE /v1/bans/{ban_id}`: unban.
    ///
    /// # Errors
    /// Unknown ban, ban not queued or active.
    pub fn revoke_ban(&self, id: u64, reason: &str, actor: &str) -> Result<Ban, ApiError> {
        let now = self.now();
        let mut out = Vec::new();
        let ban = {
            let mut core = self.lock();
            self.maintain_locked(&mut core, now, &mut out);
            Self::revoke_locked(&mut core, id, reason, now, &mut out)?
        };
        self.flush(out, actor);
        Ok(ban)
    }

    fn revoke_locked(
        core: &mut Core,
        id: u64,
        reason: &str,
        now: u64,
        out: &mut Vec<Outbound>,
    ) -> Result<Ban, ApiError> {
        let b = core.bans.bans.get_mut(&id).ok_or_else(|| unknown_ban(id))?;
        if !matches!(b.status, BanStatus::Queued | BanStatus::Active) {
            return Err(ApiError::conflict(
                "ban_not_in_effect",
                format!("ban {id} is {}", status_name(b.status)),
            ));
        }
        b.status = BanStatus::Revoked;
        b.ended_ms = Some(now);
        b.end_reason = Some(if reason.trim().is_empty() {
            "unban".to_string()
        } else {
            reason.chars().take(1000).collect()
        });
        let ban = b.summary();
        out.push(audit(
            "ban.revoke",
            format!("player:{}", ban.player),
            format!("ban {id}: {}", ban.end_reason.clone().unwrap_or_default()),
        ));
        out.push(hook(EVENT_BAN_REVOKED, &ban));
        Ok(ban)
    }

    // ------------------------------------------------------------ appeals

    /// `POST /v1/bans/{ban_id}/appeals`.
    ///
    /// # Errors
    /// Unknown ban, ban not active, appeal already open, bad statement.
    pub fn file_appeal(
        &self,
        ban_id: u64,
        req: &AppealRequest,
        actor: &str,
    ) -> Result<Appeal, ApiError> {
        check_text(
            "statement",
            &req.statement,
            self.config.bans.max_statement_chars,
        )?;
        let now = self.now();
        let mut out = Vec::new();
        let appeal = {
            let mut core = self.lock();
            self.maintain_locked(&mut core, now, &mut out);
            let ban = core
                .bans
                .bans
                .get(&ban_id)
                .cloned()
                .ok_or_else(|| unknown_ban(ban_id))?;
            if ban.status != BanStatus::Active {
                return Err(ApiError::conflict(
                    "ban_not_active",
                    format!("ban {ban_id} is {}", status_name(ban.status)),
                ));
            }
            if let Some(a) = core.bans.open_appeal(ban_id) {
                return Err(ApiError::conflict(
                    "appeal_open",
                    format!("appeal {} for ban {ban_id} is still open", a.id),
                ));
            }
            let case_id = if self.config.bans.appeal_jury {
                let bundle = core.ledger.bundle(ban.player, now, None);
                let cid =
                    core.review
                        .open_case(ban.player, &format!("valkyr-ban:{ban_id}"), now, None);
                match core.review.assign(cid, &[], self.config.review.seed) {
                    Ok(assigned) => {
                        core.evidence.insert(cid, bundle);
                        out.push(audit(
                            "review.open",
                            format!("case:{cid}"),
                            format!("appeal of ban {ban_id}, jurors {assigned:?}"),
                        ));
                        Some(cid)
                    }
                    Err(e) => {
                        core.review.cases.remove(&cid);
                        out.push(audit(
                            "review.skip",
                            format!("ban:{ban_id}"),
                            format!("no jury for the appeal: {e}"),
                        ));
                        None
                    }
                }
            } else {
                None
            };
            let id = core.bans.appeal_id();
            let a = Appeal {
                id,
                ban_id,
                player: ban.player,
                filed_by: req.filed_by,
                statement: req.statement.clone(),
                status: AppealStatus::Open,
                filed_ms: now,
                case_id,
                outcome: None,
            };
            core.bans.appeals.insert(id, a.clone());
            out.push(audit(
                "appeal.file",
                format!("ban:{ban_id}"),
                format!("appeal {id} for player {}", ban.player),
            ));
            out.push(hook(EVENT_APPEAL_FILED, &a));
            a
        };
        self.flush(out, actor);
        Ok(appeal)
    }

    /// `GET /v1/appeals`, newest first.
    pub fn list_appeals(
        &self,
        status: Option<AppealStatus>,
        player: Option<PlayerId>,
        limit: usize,
    ) -> AppealList {
        let core = self.lock();
        AppealList {
            appeals: core
                .bans
                .appeals
                .values()
                .rev()
                .filter(|a| status.is_none_or_is(a.status))
                .filter(|a| player.is_none_or_is(a.player))
                .take(limit.clamp(1, 1000))
                .cloned()
                .collect(),
        }
    }

    /// `POST /v1/appeals/{appeal_id}/decision`.
    ///
    /// # Errors
    /// Unknown or decided appeal, missing duration for `reduce`.
    pub fn decide_appeal(
        &self,
        id: u64,
        req: &DecisionRequest,
        actor: &str,
    ) -> Result<Appeal, ApiError> {
        if req.note.chars().count() > 4000 {
            return Err(ApiError::bad_request("note is longer than 4000 characters"));
        }
        let now = self.now();
        let mut out = Vec::new();
        let appeal =
            {
                let mut core = self.lock();
                self.maintain_locked(&mut core, now, &mut out);
                let a = core.bans.appeals.get(&id).cloned().ok_or_else(|| {
                    ApiError::new(404, "unknown_appeal", format!("no appeal {id}"))
                })?;
                if a.status != AppealStatus::Open {
                    return Err(ApiError::conflict(
                        "appeal_decided",
                        format!("appeal {id} was already decided"),
                    ));
                }
                let status = match req.decision {
                    AppealDecision::Uphold => AppealStatus::Upheld,
                    AppealDecision::Overturn => {
                        let ban_live = core.bans.bans.get(&a.ban_id).is_some_and(|b| {
                            matches!(b.status, BanStatus::Queued | BanStatus::Active)
                        });
                        if ban_live {
                            Self::revoke_locked(
                                &mut core,
                                a.ban_id,
                                &format!("appeal {id} overturned"),
                                now,
                                &mut out,
                            )?;
                        }
                        let had = Self::clear_locked(&mut core, a.player);
                        out.push(audit(
                            "player.clear",
                            format!("player:{}", a.player),
                            format!("appeal {id} overturned, {had} flag(s) cleared"),
                        ));
                        AppealStatus::Overturned
                    }
                    AppealDecision::Reduce => {
                        let d = req.duration_secs.filter(|d| *d > 0).ok_or_else(|| {
                            ApiError::bad_request("reduce needs duration_secs > 0")
                        })?;
                        let b = core
                            .bans
                            .bans
                            .get_mut(&a.ban_id)
                            .ok_or_else(|| unknown_ban(a.ban_id))?;
                        if b.status != BanStatus::Active {
                            return Err(ApiError::conflict(
                                "ban_not_active",
                                format!("ban {} is {}", b.id, status_name(b.status)),
                            ));
                        }
                        let start = b.started_ms.unwrap_or(now);
                        let end = start.saturating_add(d.saturating_mul(1000));
                        if b.kind == BanKind::Temporary && b.expires_ms.is_some_and(|e| e <= end) {
                            return Err(ApiError::bad_request(
                                "duration_secs must shorten the ban",
                            ));
                        }
                        b.kind = BanKind::Temporary;
                        b.duration_secs = Some(d);
                        b.expires_ms = Some(end);
                        let updated = b.summary();
                        out.push(audit(
                            "ban.reduce",
                            format!("player:{}", updated.player),
                            format!("ban {} reduced to {d} s on appeal {id}", updated.id),
                        ));
                        out.push(hook(EVENT_BAN_UPDATED, &updated));
                        self.maintain_locked(&mut core, now, &mut out);
                        AppealStatus::Reduced
                    }
                };
                let a = core.bans.appeals.get_mut(&id).ok_or_else(|| {
                    ApiError::new(404, "unknown_appeal", format!("no appeal {id}"))
                })?;
                a.status = status;
                a.outcome = Some(AppealOutcome {
                    decision: req.decision,
                    note: req.note.clone(),
                    reviewer: actor.to_string(),
                    decided_ms: now,
                });
                let a = a.clone();
                out.push(audit(
                    "appeal.decide",
                    format!("ban:{}", a.ban_id),
                    format!("appeal {id}: {:?} {}", req.decision, req.note),
                ));
                out.push(hook(EVENT_APPEAL_DECIDED, &a));
                a
            };
        self.flush(out, actor);
        Ok(appeal)
    }

    // ------------------------------------------------------------ warnings, kicks

    /// `POST /v1/warnings`.
    ///
    /// # Errors
    /// Bad scope, reason or match id.
    pub fn warn(&self, req: &WarningRequest, actor: &str) -> Result<Warning, ApiError> {
        check_scope(&req.scope)?;
        check_text("reason", &req.reason, 1000)?;
        check_match(&req.match_id)?;
        let now = self.now();
        let w = self.lock().bans.add_warning(Warning {
            id: 0,
            player: req.player,
            reason: req.reason.clone(),
            scope: req.scope.clone(),
            match_id: req.match_id.clone(),
            by: actor.to_string(),
            at_ms: now,
        });
        self.flush(
            vec![
                audit(
                    "warning.create",
                    format!("player:{}", w.player),
                    format!("warning {} ({}): {}", w.id, w.scope, w.reason),
                ),
                hook(EVENT_WARNING, &w),
            ],
            actor,
        );
        Ok(w)
    }

    /// `POST /v1/kicks`. The kick is also queued on `GET /v1/actions`.
    ///
    /// # Errors
    /// Bad reason or match id.
    pub fn kick(&self, req: &KickRequest, actor: &str) -> Result<Kick, ApiError> {
        check_text("reason", &req.reason, 1000)?;
        check_match(&req.match_id)?;
        let now = self.now();
        let k = {
            let mut core = self.lock();
            let item = self.push_action(
                &mut core,
                req.player,
                Action::Kick,
                format!("kick: {}", req.reason),
                req.match_id.clone(),
                now,
            );
            core.bans.add_kick(Kick {
                id: 0,
                player: req.player,
                reason: req.reason.clone(),
                match_id: req.match_id.clone(),
                by: actor.to_string(),
                at_ms: now,
                action_id: item.id,
            })
        };
        self.flush(
            vec![
                audit(
                    "kick.create",
                    format!("player:{}", k.player),
                    format!("kick {}: {}", k.id, k.reason),
                ),
                hook(EVENT_KICK, &k),
            ],
            actor,
        );
        Ok(k)
    }

    // ------------------------------------------------------------ waves

    /// `GET /v1/waves`.
    pub fn waves(&self) -> WavesResponse {
        self.maintain();
        let core = self.lock();
        let mode = self.config.bans.wave_mode;
        WavesResponse {
            mode: match mode {
                WaveMode::Off => "off",
                WaveMode::Interval => "interval",
                WaveMode::Delay => "delay",
            }
            .into(),
            next_wave_ms: match mode {
                WaveMode::Interval => core.bans.next_wave_ms.or(core.bans.earliest_queued()),
                _ => core.bans.earliest_queued(),
            },
            queued: core
                .bans
                .bans
                .values()
                .filter(|b| b.status == BanStatus::Queued)
                .map(Ban::summary)
                .collect(),
            history: core.bans.waves.iter().rev().take(50).cloned().collect(),
        }
    }

    /// `POST /v1/waves/run`: activates every queued ban now.
    pub fn run_wave(&self, actor: &str) -> Wave {
        let now = self.now();
        let mut out = Vec::new();
        let wave = {
            let mut core = self.lock();
            self.maintain_locked(&mut core, now, &mut out);
            let ids = core.bans.due(now, true);
            self.run_wave_locked(&mut core, ids, WaveTrigger::Manual, now, &mut out)
        };
        self.flush(out, actor);
        wave
    }

    // ------------------------------------------------------------ links

    fn links_view(
        &self,
        core: &Core,
        player: PlayerId,
        scopes: &[String],
        now: u64,
    ) -> PlayerLinks {
        let linked = core
            .linker
            .as_ref()
            .map(|l| l.linked(player))
            .unwrap_or_default();
        let mut shared = 0;
        let links = linked
            .into_iter()
            .map(|l| {
                let bans: Vec<u64> = core
                    .bans
                    .in_effect(l.other, scopes, now)
                    .into_iter()
                    .filter(|b| b.kind != BanKind::Shadow)
                    .map(|b| b.id)
                    .collect();
                if !bans.is_empty() {
                    shared += l.shared_kinds.len();
                }
                LinkView {
                    account: l.other,
                    shared_kinds: l.shared_kinds,
                    bans_in_effect: bans,
                }
            })
            .collect();
        PlayerLinks {
            player,
            links,
            evasion_risk: evasion_risk(shared),
        }
    }

    fn links_enabled(&self) -> Result<(), ApiError> {
        if self.config.links.enabled {
            Ok(())
        } else {
            Err(ApiError::conflict(
                "links_disabled",
                "account linking is off; set [links] enabled = true and a salt",
            ))
        }
    }

    /// `POST /v1/links`.
    ///
    /// # Errors
    /// Linking disabled, kind not allowed, empty or oversized token.
    pub fn add_link(&self, req: &LinkRequest, actor: &str) -> Result<PlayerLinks, ApiError> {
        self.links_enabled()?;
        let kind_ok = !req.kind.is_empty()
            && req.kind.len() <= 32
            && req
                .kind
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
        if !kind_ok {
            return Err(ApiError::bad_request(
                "kind is 1 to 32 characters of a-z 0-9 _ -",
            ));
        }
        let kinds = &self.config.links.kinds;
        if !kinds.is_empty() && !kinds.contains(&req.kind) {
            return Err(ApiError::new(
                400,
                "kind_not_allowed",
                format!("kind '{}' is not in links.kinds", req.kind),
            ));
        }
        if req.token.is_empty() || req.token.len() > 512 {
            return Err(ApiError::bad_request("token is 1 to 512 bytes"));
        }
        let now = self.now();
        let view = {
            let mut core = self.lock();
            if let Some(l) = core.linker.as_mut() {
                l.add_token_at(req.player, &req.kind, &req.token, now);
            }
            self.links_view(&core, req.player, &[], now)
        };
        self.audit(
            actor,
            "link.add",
            &format!("player:{}", req.player),
            &format!("kind {}, {} linked account(s)", req.kind, view.links.len()),
        );
        Ok(view)
    }

    /// `GET /v1/players/{player}/links`.
    ///
    /// # Errors
    /// Linking disabled.
    pub fn player_links(&self, player: PlayerId, actor: &str) -> Result<PlayerLinks, ApiError> {
        self.links_enabled()?;
        self.maintain();
        let now = self.now();
        let view = self.links_view(&self.lock(), player, &[], now);
        self.audit(
            actor,
            "link.query",
            &format!("player:{player}"),
            &format!("{} linked account(s)", view.links.len()),
        );
        Ok(view)
    }

    // ------------------------------------------------------------ standing

    /// `GET /v1/players/{player}/standing`: bans in effect in the given
    /// scopes, shadow status and the ban evasion check.
    pub fn standing(&self, player: PlayerId, scopes: &[String], actor: &str) -> Standing {
        let now = self.now();
        let mut out = Vec::new();
        let standing = {
            let mut core = self.lock();
            self.maintain_locked(&mut core, now, &mut out);
            let bans: Vec<Ban> = core
                .bans
                .in_effect(player, scopes, now)
                .into_iter()
                .map(Ban::summary)
                .collect();
            let banned = bans.iter().any(|b| b.kind != BanKind::Shadow);
            let shadow = bans.iter().any(|b| b.kind == BanKind::Shadow);
            let mut linked_banned = Vec::new();
            let mut shared = 0;
            if let Some(l) = core.linker.as_ref() {
                for link in l.linked(player) {
                    let mut counted = false;
                    for b in core.bans.in_effect(link.other, scopes, now) {
                        if b.kind == BanKind::Shadow {
                            continue;
                        }
                        if !counted {
                            shared += link.shared_kinds.len();
                            counted = true;
                        }
                        linked_banned.push(EvasionLink {
                            account: link.other,
                            shared_kinds: link.shared_kinds.clone(),
                            ban_id: b.id,
                            kind: b.kind,
                            scope: b.scope.clone(),
                        });
                    }
                }
            }
            let risk = evasion_risk(shared);
            let recent = core
                .evasion_flagged
                .get(&player)
                .is_some_and(|t| now.saturating_sub(*t) < EVASION_FLAG_EVERY_MS);
            if risk > 0.0 && self.config.links.evasion_flag && !recent && !banned {
                core.evasion_flagged.insert(player, now);
                let accounts: Vec<u64> = linked_banned.iter().map(|l| l.account).collect();
                let flag = Flag::new(
                    "account.ban_evasion",
                    Category::Account,
                    player,
                    now,
                    risk,
                    format!("shares identifiers with banned account(s) {accounts:?}"),
                    vec![valkyr_core::Evidence::info("evasion_risk", risk, "share")],
                );
                out.push(audit(
                    "evasion.flag",
                    format!("player:{player}"),
                    format!("linked to banned account(s) {accounts:?}, risk {risk:.2}"),
                ));
                self.judge(&mut core, vec![flag], None, now, &mut out);
            }
            Standing {
                player,
                scopes: scopes.to_vec(),
                allowed: !banned,
                banned,
                shadow,
                bans,
                warnings: core.bans.warnings_of(player, scopes),
                evasion: Evasion {
                    risk,
                    linked_banned,
                },
            }
        };
        self.flush(out, actor);
        standing
    }

    // ------------------------------------------------------------ guard

    /// `POST /v1/guard/signals`.
    ///
    /// # Errors
    /// Guard disabled, unknown key, bad signature or payload, stale or
    /// replayed envelope, unresolvable player.
    pub fn guard_signals(
        &self,
        env: &GuardEnvelope,
        actor: &str,
    ) -> Result<GuardResponse, ApiError> {
        let g = &self.config.guard;
        if !g.enabled {
            return Err(ApiError::conflict(
                "guard_disabled",
                "guard signals are off; set [guard] enabled = true and pin keys",
            ));
        }
        let payload = crate::guard::verify(&self.guard_keys, env).map_err(|e| match e {
            crate::guard::GuardError::UnknownKey => {
                ApiError::new(401, "unknown_guard_key", e.to_string())
            }
            crate::guard::GuardError::BadSignature => {
                ApiError::new(401, "bad_signature", e.to_string())
            }
            crate::guard::GuardError::BadPayload(_) => {
                ApiError::new(400, "invalid_payload", e.to_string())
            }
        })?;
        let now = self.now();
        let skew = now.abs_diff(payload.sent_ms);
        if skew > g.max_skew_secs.saturating_mul(1000) {
            return Err(ApiError::new(
                400,
                "stale_signal",
                format!("sent_ms is {skew} ms away from the server clock"),
            ));
        }
        if payload.signals.len() > g.max_signals {
            return Err(ApiError::new(
                413,
                "too_many_signals",
                format!("at most {} signals per envelope", g.max_signals),
            ));
        }
        let mut out = Vec::new();
        let resp = {
            let mut core = self.lock();
            let from_session = payload
                .session_id
                .as_ref()
                .and_then(|s| core.sessions.get(s))
                .map(|s| s.player);
            let player = match (from_session, payload.player) {
                (Some(a), Some(b)) if a != b => {
                    return Err(ApiError::conflict(
                        "player_mismatch",
                        format!("session belongs to player {a}, payload names {b}"),
                    ))
                }
                (Some(a), _) | (None, Some(a)) => a,
                (None, None) => {
                    return Err(ApiError::new(
                        422,
                        "unknown_player",
                        "payload names no player and no live session",
                    ))
                }
            };
            let slot = format!(
                "{}/{}",
                env.key_id,
                payload
                    .session_id
                    .clone()
                    .unwrap_or_else(|| format!("player:{player}"))
            );
            if core.guard_seq.get(&slot).is_some_and(|s| payload.seq <= *s) {
                return Err(ApiError::conflict(
                    "replayed_signal",
                    format!("seq {} is not above the last accepted one", payload.seq),
                ));
            }
            core.guard_seq.insert(slot, payload.seq);
            let (flags, records, ignored) =
                crate::guard::to_flags(&payload, &env.key_id, player, now, &g.weights);
            let q = core.signals.entry(player).or_default();
            for r in &records {
                q.push_back(r.clone());
                while q.len() > SIGNALS_KEPT {
                    q.pop_front();
                }
            }
            self.metrics.add_events(1);
            let verdicts = self.judge(&mut core, flags, None, now, &mut out);
            if !records.is_empty() {
                out.push(hook(
                    EVENT_GUARD_SIGNAL,
                    &GuardSignalData {
                        player,
                        session_id: payload.session_id.clone(),
                        seq: payload.seq,
                        signals: records.clone(),
                        verdict: verdicts.first().cloned(),
                    },
                ));
            }
            GuardResponse {
                player,
                accepted: records.len(),
                ignored,
                verdicts,
            }
        };
        self.flush(out, actor);
        Ok(resp)
    }
}

fn unknown_ban(id: u64) -> ApiError {
    ApiError::new(404, "unknown_ban", format!("no ban {id}"))
}

trait NoneOrIs<T> {
    fn is_none_or_is(&self, v: T) -> bool;
}

impl<T: PartialEq + Copy> NoneOrIs<T> for Option<T> {
    fn is_none_or_is(&self, v: T) -> bool {
        match self {
            None => true,
            Some(x) => *x == v,
        }
    }
}
