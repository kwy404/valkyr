//! HTTP routing, authentication and JSON encoding, independent of the
//! transport: [`dispatch`] turns an [`ApiRequest`] into a [`Reply`].

use crate::auth::{AuthError, Principal, Role};
use crate::limits::{fingerprint, valid_key, Begin, StoredReply};
use crate::state::{ApiError, App};
use crate::types::*;
use serde::de::DeserializeOwned;
use serde::Serialize;
use valkyr_core::{PlayerId, World};

/// Every route as `(method, path template)`. Templates use `{name}` for
/// path parameters, exactly like `docs/openapi.json`.
pub const ROUTES: &[(&str, &str)] = &[
    ("POST", "/v1/matches/{match_id}/events"),
    ("PUT", "/v1/matches/{match_id}/world"),
    ("POST", "/v1/matches/{match_id}/end"),
    ("GET", "/v1/actions"),
    ("GET", "/v1/players/{player}/trust"),
    ("GET", "/v1/players/{player}/verdicts"),
    ("GET", "/v1/players/{player}/evidence"),
    ("POST", "/v1/players/{player}/clear"),
    ("POST", "/v1/sessions"),
    ("POST", "/v1/sessions/{session_id}/heartbeat"),
    ("POST", "/v1/review/jurors"),
    ("POST", "/v1/review/cases"),
    ("GET", "/v1/review/cases"),
    ("GET", "/v1/review/cases/{case_id}"),
    ("POST", "/v1/review/cases/{case_id}/votes"),
    ("POST", "/v1/review/cases/{case_id}/close"),
    ("GET", "/v1/review/collusion"),
    ("GET", "/v1/health"),
    ("GET", "/v1/audit"),
    ("GET", "/metrics"),
    ("GET", "/review"),
    ("POST", "/v1/bans"),
    ("GET", "/v1/bans"),
    ("GET", "/v1/bans/{ban_id}"),
    ("DELETE", "/v1/bans/{ban_id}"),
    ("POST", "/v1/bans/{ban_id}/appeals"),
    ("GET", "/v1/appeals"),
    ("POST", "/v1/appeals/{appeal_id}/decision"),
    ("POST", "/v1/warnings"),
    ("POST", "/v1/kicks"),
    ("GET", "/v1/waves"),
    ("POST", "/v1/waves/run"),
    ("POST", "/v1/links"),
    ("GET", "/v1/players/{player}/links"),
    ("GET", "/v1/players/{player}/standing"),
    ("POST", "/v1/guard/signals"),
    ("GET", "/v1/stream"),
];

/// A transport independent request.
#[derive(Clone, Debug, Default)]
pub struct ApiRequest {
    /// Upper case method.
    pub method: String,
    /// Path without the query.
    pub path: String,
    /// Raw query string (without `?`).
    pub query: String,
    /// `Authorization` header value.
    pub authorization: Option<String>,
    /// `Idempotency-Key` header value.
    pub idempotency_key: Option<String>,
    /// Body.
    pub body: Vec<u8>,
}

impl ApiRequest {
    /// Builds a request from a method, a URL path with optional query, an
    /// optional bearer key and a body.
    pub fn new(method: &str, url: &str, key: Option<&str>, body: &[u8]) -> ApiRequest {
        let (path, query) = url.split_once('?').unwrap_or((url, ""));
        ApiRequest {
            method: method.to_ascii_uppercase(),
            path: path.to_string(),
            query: query.to_string(),
            authorization: key.map(|k| format!("Bearer {k}")),
            idempotency_key: None,
            body: body.to_vec(),
        }
    }

    /// Adds an `Idempotency-Key`.
    pub fn with_idempotency_key(mut self, k: &str) -> ApiRequest {
        self.idempotency_key = Some(k.to_string());
        self
    }
}

/// A transport independent response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    /// Status code.
    pub status: u16,
    /// Content type (empty for 204).
    pub content_type: &'static str,
    /// Extra headers.
    pub headers: Vec<(&'static str, String)>,
    /// Body.
    pub body: Vec<u8>,
}

impl Reply {
    /// JSON reply.
    pub fn json<T: Serialize>(status: u16, v: &T) -> Reply {
        Reply {
            status,
            content_type: "application/json",
            headers: Vec::new(),
            body: serde_json::to_vec(v).unwrap_or_else(|_| b"null".to_vec()),
        }
    }
    /// 204 reply.
    pub fn no_content() -> Reply {
        Reply {
            status: 204,
            content_type: "",
            headers: Vec::new(),
            body: Vec::new(),
        }
    }
    /// Error reply.
    pub fn error(e: &ApiError) -> Reply {
        let mut r = Reply::json(
            e.status,
            &ErrorBody {
                error: ErrorDetail {
                    code: e.code.to_string(),
                    message: e.message.clone(),
                },
            },
        );
        if let Some(s) = e.retry_after {
            r.headers.push(("Retry-After", s.to_string()));
        }
        r
    }
    /// Body as text (tests).
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// Matches a path against a template and returns the parameters.
pub fn match_route<'a>(
    template: &'static str,
    path: &'a str,
) -> Option<Vec<(&'static str, &'a str)>> {
    let mut params = Vec::new();
    let t: Vec<&'static str> = template.trim_matches('/').split('/').collect();
    let p: Vec<&str> = path
        .trim_end_matches('/')
        .trim_start_matches('/')
        .split('/')
        .collect();
    if t.len() != p.len() {
        return None;
    }
    for (ts, ps) in t.iter().zip(p.iter()) {
        if ts.len() > 2 && ts.starts_with('{') && ts.ends_with('}') {
            if ps.is_empty() {
                return None;
            }
            params.push((&ts[1..ts.len() - 1], *ps));
        } else if ts != ps {
            return None;
        }
    }
    Some(params)
}

fn query_param<'a>(q: &'a str, name: &str) -> Option<&'a str> {
    q.split('&')
        .filter_map(|kv| kv.split_once('=').or(Some((kv, ""))))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}

fn nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// Percent decodes a query value (`+` is a space).
pub fn percent_decode(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => match (nibble(b[i + 1]), nibble(b[i + 2])) {
                (Some(h), Some(l)) => {
                    out.push((h << 4) | l);
                    i += 2;
                }
                _ => out.push(b'%'),
            },
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_text(q: &str, name: &str) -> Option<String> {
    query_param(q, name)
        .map(percent_decode)
        .filter(|s| !s.is_empty())
}

fn query_u64(q: &str, name: &str) -> Result<Option<u64>, ApiError> {
    match query_param(q, name) {
        None | Some("") => Ok(None),
        Some(v) => v.parse().map(Some).map_err(|_| {
            ApiError::bad_request(format!(
                "query parameter '{name}' must be an unsigned integer"
            ))
        }),
    }
}

fn body<T: DeserializeOwned>(req: &ApiRequest) -> Result<T, ApiError> {
    if req.body.is_empty() {
        return Err(ApiError::new(400, "invalid_json", "request body is empty"));
    }
    serde_json::from_slice(&req.body).map_err(|e| ApiError::new(400, "invalid_json", e.to_string()))
}

fn param_u64(params: &[(&str, &str)], name: &str) -> Result<u64, ApiError> {
    let v = params
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| *v)
        .unwrap_or("");
    v.parse().map_err(|_| {
        ApiError::bad_request(format!(
            "path parameter '{name}' must be an unsigned integer"
        ))
    })
}

fn param<'a>(params: &[(&str, &'a str)], name: &str) -> &'a str {
    params
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| *v)
        .unwrap_or("")
}

fn require<'a>(app: &'a App, req: &ApiRequest, role: Role) -> Result<&'a Principal, ApiError> {
    require_any(app, req, &[role])
}

/// Authenticates, applies the key's rate limit and checks that the key
/// holds one of `roles` (or `admin`).
fn require_any<'a>(
    app: &'a App,
    req: &ApiRequest,
    roles: &[Role],
) -> Result<&'a Principal, ApiError> {
    let p = app
        .keys
        .authenticate(req.authorization.as_deref())
        .map_err(|e| match e {
            AuthError::Missing => ApiError::new(
                401,
                "unauthorized",
                "missing Authorization: Bearer <key> header",
            ),
            AuthError::Invalid => ApiError::new(401, "unauthorized", "unknown API key"),
        })?;
    app.check_rate(p)?;
    if !roles.iter().any(|r| p.has(*r)) {
        let names: Vec<&str> = roles.iter().map(|r| r.as_str()).collect();
        return Err(ApiError::forbidden(format!(
            "this key lacks the '{}' role",
            names.join("' or '")
        )));
    }
    Ok(p)
}

/// Authenticates a `GET /v1/stream` request (role `read`) and parses its
/// filter: `types` (comma separated, `ban` matches every `ban.*`),
/// `player` and `match`.
///
/// # Errors
/// Authentication, role, rate limit or bad query values.
pub fn stream_filter(app: &App, req: &ApiRequest) -> Result<crate::stream::Filter, ApiError> {
    require(app, req, Role::Read)?;
    let q = req.query.as_str();
    let types = query_text(q, "types")
        .map(|t| {
            t.split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let match_id = query_text(q, "match");
    if let Some(m) = &match_id {
        if !crate::state::valid_match_id(m) {
            return Err(ApiError::new(400, "invalid_match_id", "bad match id"));
        }
    }
    Ok(crate::stream::Filter {
        types,
        player: query_u64(q, "player")?,
        match_id,
    })
}

fn scopes_of(q: &str) -> Result<Vec<String>, ApiError> {
    crate::moderation::parse_scopes(&query_text(q, "scope").unwrap_or_default())
        .map_err(|m| ApiError::new(400, "invalid_scope", m))
}

/// Resolves the juror a review request acts as. Keys bound to a juror can
/// only act as that juror; admins and unbound review keys may name one.
fn juror_for(p: &Principal, explicit: Option<u64>) -> Result<Option<u64>, ApiError> {
    match (p.juror, explicit) {
        (Some(b), Some(e)) if b != e && !p.is_admin() => Err(ApiError::forbidden(format!(
            "this key is bound to juror {b}"
        ))),
        (_, Some(e)) => Ok(Some(e)),
        (Some(b), None) => Ok(Some(b)),
        (None, None) => Ok(None),
    }
}

fn run(app: &App, req: &ApiRequest) -> Reply {
    match route(app, req) {
        Ok(r) => r,
        Err(e) => Reply::error(&e),
    }
}

/// Handles one request. A `POST` with an `Idempotency-Key` header is
/// executed once per key and API key; repeating it within
/// `server.idempotency_ttl_secs` replays the stored response with
/// `Idempotent-Replayed: true`, and reusing the key for a different request
/// answers 422.
pub fn dispatch(app: &App, req: &ApiRequest) -> Reply {
    let reply = match (&req.idempotency_key, req.method.as_str()) {
        (Some(k), "POST") => idempotent(app, req, k),
        _ => run(app, req),
    };
    app.metrics.add_request(reply.status);
    reply
}

fn idempotent(app: &App, req: &ApiRequest, key: &str) -> Reply {
    if !valid_key(key) {
        return Reply::error(&ApiError::new(
            400,
            "invalid_idempotency_key",
            "Idempotency-Key is 1 to 255 visible ASCII characters",
        ));
    }
    let Ok(p) = app.keys.authenticate(req.authorization.as_deref()) else {
        return run(app, req);
    };
    let name = p.name.clone();
    let fp = fingerprint(&req.method, &req.path, &req.query, &req.body);
    let s = &app.config.server;
    match app.idempotency.begin(
        &name,
        key,
        &fp,
        app.now(),
        s.idempotency_ttl_secs.saturating_mul(1000),
        s.idempotency_max,
    ) {
        Begin::Replay(r) => Reply {
            status: r.status,
            content_type: if r.content_type == "application/json" {
                "application/json"
            } else {
                ""
            },
            headers: vec![("Idempotent-Replayed", "true".into())],
            body: r.body.into_bytes(),
        },
        Begin::Mismatch => Reply::error(&ApiError::new(
            422,
            "idempotency_key_reused",
            "this Idempotency-Key was used for a different request",
        )),
        Begin::InFlight => Reply::error(&ApiError::conflict(
            "idempotency_in_progress",
            "a request with this Idempotency-Key is still running",
        )),
        Begin::Fresh => {
            let r = run(app, req);
            let keep = r.status < 500 && r.status != 429 && r.status != 401;
            app.idempotency.finish(
                &name,
                key,
                keep.then(|| StoredReply {
                    status: r.status,
                    content_type: r.content_type.to_string(),
                    body: String::from_utf8_lossy(&r.body).into_owned(),
                }),
            );
            r
        }
    }
}

fn route(app: &App, req: &ApiRequest) -> Result<Reply, ApiError> {
    let mut allowed: Vec<&str> = Vec::new();
    for (method, template) in ROUTES {
        let Some(params) = match_route(template, &req.path) else {
            continue;
        };
        if *method != req.method && !(req.method == "HEAD" && *method == "GET") {
            allowed.push(method);
            continue;
        }
        return handle(app, req, template, &params);
    }
    if !allowed.is_empty() {
        let mut r = Reply::error(&ApiError::new(
            405,
            "method_not_allowed",
            format!("use {}", allowed.join(", ")),
        ));
        r.headers.push(("Allow", allowed.join(", ")));
        return Ok(r);
    }
    Err(ApiError::not_found(format!("no route for {}", req.path)))
}

fn handle(
    app: &App,
    req: &ApiRequest,
    template: &str,
    params: &[(&str, &str)],
) -> Result<Reply, ApiError> {
    let q = req.query.as_str();
    let player = || -> Result<PlayerId, ApiError> { param_u64(params, "player") };
    match template {
        "/v1/health" => Ok(Reply::json(200, &app.health())),
        "/review" => Ok(crate::ui::page()),
        "/metrics" => {
            if let Some(t) = &app.config.server.metrics_token {
                if !crate::auth::token_matches(req.authorization.as_deref(), t) {
                    return Err(ApiError::new(401, "unauthorized", "metrics token required"));
                }
            }
            Ok(Reply {
                status: 200,
                content_type: "text/plain; version=0.0.4; charset=utf-8",
                headers: Vec::new(),
                body: app.metrics.render().into_bytes(),
            })
        }
        "/v1/matches/{match_id}/events" => {
            let p = require(app, req, Role::Ingest)?;
            let b: EventBatch = body(req)?;
            Ok(Reply::json(
                200,
                &app.ingest(param(params, "match_id"), &b.events, &p.name)?,
            ))
        }
        "/v1/matches/{match_id}/world" => {
            require(app, req, Role::Ingest)?;
            let w: World = body(req)?;
            app.set_world(param(params, "match_id"), w)?;
            Ok(Reply::no_content())
        }
        "/v1/matches/{match_id}/end" => {
            let p = require(app, req, Role::Ingest)?;
            Ok(Reply::json(
                200,
                &app.end_match(param(params, "match_id"), &p.name)?,
            ))
        }
        "/v1/actions" => {
            require(app, req, Role::Ingest)?;
            let since = query_u64(q, "since")?.unwrap_or(0);
            let limit = query_u64(q, "limit")?.unwrap_or(100) as usize;
            Ok(Reply::json(200, &app.actions(since, limit)))
        }
        "/v1/players/{player}/trust" => {
            require(app, req, Role::Read)?;
            Ok(Reply::json(200, &app.trust(player()?)))
        }
        "/v1/players/{player}/verdicts" => {
            require(app, req, Role::Read)?;
            let limit = query_u64(q, "limit")?.unwrap_or(50).min(1000) as usize;
            Ok(Reply::json(200, &app.verdicts(player()?, limit)))
        }
        "/v1/players/{player}/evidence" => {
            require(app, req, Role::Read)?;
            Ok(Reply::json(200, &app.evidence(player()?)))
        }
        "/v1/players/{player}/clear" => {
            let p = require(app, req, Role::Admin)?;
            app.clear(player()?, &p.name);
            Ok(Reply::no_content())
        }
        "/v1/sessions" => {
            require(app, req, Role::Ingest)?;
            let b: SessionRequest = body(req)?;
            Ok(Reply::json(200, &app.open_session(&b)?))
        }
        "/v1/sessions/{session_id}/heartbeat" => {
            let p = require(app, req, Role::Ingest)?;
            let b: HeartbeatRequest = body(req)?;
            Ok(Reply::json(
                200,
                &app.heartbeat(param(params, "session_id"), &b, &p.name)?,
            ))
        }
        "/v1/review/jurors" => {
            let p = require(app, req, Role::Admin)?;
            let b: JurorRequest = body(req)?;
            app.add_juror(&b, &p.name)?;
            Ok(Reply::no_content())
        }
        "/v1/review/cases" if req.method == "POST" => {
            let p = require(app, req, Role::Admin)?;
            let b: CaseRequest = body(req)?;
            Ok(Reply::json(200, &app.open_case(&b, &p.name)?))
        }
        "/v1/review/cases" => {
            let p = require(app, req, Role::Review)?;
            let juror = juror_for(p, query_u64(q, "juror")?)?;
            if juror.is_none() && !p.is_admin() {
                return Err(ApiError::bad_request(
                    "pass ?juror=<id> (or use a key bound to a juror)",
                ));
            }
            Ok(Reply::json(200, &app.list_cases(juror)))
        }
        "/v1/review/cases/{case_id}" => {
            let p = require(app, req, Role::Review)?;
            let juror = juror_for(p, query_u64(q, "juror")?)?;
            if juror.is_none() && !p.is_admin() {
                return Err(ApiError::bad_request(
                    "pass ?juror=<id> (or use a key bound to a juror)",
                ));
            }
            let id = param_u64(params, "case_id")?;
            let juror = if p.is_admin() && query_u64(q, "juror")?.is_none() {
                None
            } else {
                juror
            };
            Ok(Reply::json(200, &app.get_case(id, juror)?))
        }
        "/v1/review/cases/{case_id}/votes" => {
            let p = require(app, req, Role::Review)?;
            let b: VoteRequest = body(req)?;
            let juror = juror_for(p, b.juror)?.ok_or_else(|| {
                ApiError::bad_request("body field 'juror' is required for this key")
            })?;
            app.vote(param_u64(params, "case_id")?, juror, b.choice, &p.name)?;
            Ok(Reply::no_content())
        }
        "/v1/review/cases/{case_id}/close" => {
            let p = require(app, req, Role::Admin)?;
            Ok(Reply::json(
                200,
                &app.close_case(param_u64(params, "case_id")?, &p.name)?,
            ))
        }
        "/v1/review/collusion" => {
            require(app, req, Role::Admin)?;
            Ok(Reply::json(200, &app.collusion()))
        }
        "/v1/bans" if req.method == "POST" => {
            let p = require(app, req, Role::Moderator)?;
            let b: BanRequest = body(req)?;
            Ok(Reply::json(201, &app.create_ban(&b, &p.name)?))
        }
        "/v1/bans" => {
            require(app, req, Role::Moderator)?;
            let status = query_text(q, "status")
                .map(|s| crate::state::parse_status(&s))
                .transpose()?;
            let limit = query_u64(q, "limit")?.unwrap_or(100) as usize;
            Ok(Reply::json(
                200,
                &app.list_bans(query_u64(q, "player")?, &scopes_of(q)?, status, limit),
            ))
        }
        "/v1/bans/{ban_id}" if req.method == "DELETE" => {
            let p = require(app, req, Role::Moderator)?;
            let reason = query_text(q, "reason").unwrap_or_default();
            Ok(Reply::json(
                200,
                &app.revoke_ban(param_u64(params, "ban_id")?, &reason, &p.name)?,
            ))
        }
        "/v1/bans/{ban_id}" => {
            require(app, req, Role::Moderator)?;
            Ok(Reply::json(
                200,
                &app.get_ban(param_u64(params, "ban_id")?)?,
            ))
        }
        "/v1/bans/{ban_id}/appeals" => {
            let p = require_any(app, req, &[Role::Moderator, Role::Ingest])?;
            let b: AppealRequest = body(req)?;
            Ok(Reply::json(
                201,
                &app.file_appeal(param_u64(params, "ban_id")?, &b, &p.name)?,
            ))
        }
        "/v1/appeals" => {
            require(app, req, Role::Moderator)?;
            let status = query_text(q, "status")
                .map(|s| crate::state::parse_appeal_status(&s))
                .transpose()?;
            let limit = query_u64(q, "limit")?.unwrap_or(100) as usize;
            Ok(Reply::json(
                200,
                &app.list_appeals(status, query_u64(q, "player")?, limit),
            ))
        }
        "/v1/appeals/{appeal_id}/decision" => {
            let p = require(app, req, Role::Moderator)?;
            let b: DecisionRequest = body(req)?;
            Ok(Reply::json(
                200,
                &app.decide_appeal(param_u64(params, "appeal_id")?, &b, &p.name)?,
            ))
        }
        "/v1/warnings" => {
            let p = require(app, req, Role::Moderator)?;
            let b: WarningRequest = body(req)?;
            Ok(Reply::json(201, &app.warn(&b, &p.name)?))
        }
        "/v1/kicks" => {
            let p = require(app, req, Role::Moderator)?;
            let b: KickRequest = body(req)?;
            Ok(Reply::json(201, &app.kick(&b, &p.name)?))
        }
        "/v1/waves" => {
            require(app, req, Role::Moderator)?;
            Ok(Reply::json(200, &app.waves()))
        }
        "/v1/waves/run" => {
            let p = require(app, req, Role::Admin)?;
            Ok(Reply::json(200, &app.run_wave(&p.name)))
        }
        "/v1/links" => {
            let p = require_any(app, req, &[Role::Moderator, Role::Ingest])?;
            let b: LinkRequest = body(req)?;
            Ok(Reply::json(200, &app.add_link(&b, &p.name)?))
        }
        "/v1/players/{player}/links" => {
            let p = require(app, req, Role::Moderator)?;
            Ok(Reply::json(200, &app.player_links(player()?, &p.name)?))
        }
        "/v1/players/{player}/standing" => {
            let p = require_any(app, req, &[Role::Ingest, Role::Read])?;
            Ok(Reply::json(
                200,
                &app.standing(player()?, &scopes_of(q)?, &p.name),
            ))
        }
        "/v1/guard/signals" => {
            let p = require(app, req, Role::Ingest)?;
            let b: GuardEnvelope = body(req)?;
            Ok(Reply::json(200, &app.guard_signals(&b, &p.name)?))
        }
        "/v1/stream" => {
            stream_filter(app, req)?;
            Err(ApiError::new(
                400,
                "stream_unavailable",
                "the event stream needs the HTTP transport",
            ))
        }
        "/v1/audit" => {
            require(app, req, Role::Admin)?;
            let limit = query_u64(q, "limit")?.unwrap_or(100).min(10_000) as usize;
            Ok(Reply::json(
                200,
                &AuditResponse {
                    entries: app.audit.recent(limit),
                },
            ))
        }
        _ => Err(ApiError::not_found("no handler")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_match() {
        assert_eq!(
            match_route("/v1/players/{player}/trust", "/v1/players/7/trust"),
            Some(vec![("player", "7")])
        );
        assert_eq!(
            match_route("/v1/matches/{match_id}/events", "/v1/matches/m-1/events/"),
            Some(vec![("match_id", "m-1")])
        );
        assert_eq!(
            match_route("/v1/players/{player}/trust", "/v1/players//trust"),
            None
        );
        assert_eq!(match_route("/v1/health", "/v1/healthz"), None);
        assert_eq!(match_route("/v1/health", "/v1/health/x"), None);
        assert_eq!(match_route("/review", "/review"), Some(vec![]));
    }

    #[test]
    fn decoding() {
        assert_eq!(percent_decode("game%3Aa%2Cserver%3Ab"), "game:a,server:b");
        assert_eq!(percent_decode("a+b%2"), "a b%2");
        assert_eq!(percent_decode("%zz"), "%zz");
        assert_eq!(
            query_text("reason=cleared+on%20appeal", "reason").unwrap(),
            "cleared on appeal"
        );
    }

    #[test]
    fn queries() {
        assert_eq!(query_param("since=4&limit=2", "limit"), Some("2"));
        assert_eq!(query_param("a&since=4", "a"), Some(""));
        assert_eq!(query_u64("since=x", "since").unwrap_err().status, 400);
        assert_eq!(query_u64("since=", "since").unwrap(), None);
    }

    #[test]
    fn juror_binding() {
        let bound = Principal {
            name: "j".into(),
            roles: vec![Role::Review],
            juror: Some(4),
        };
        assert_eq!(juror_for(&bound, None).unwrap(), Some(4));
        assert_eq!(juror_for(&bound, Some(4)).unwrap(), Some(4));
        assert_eq!(juror_for(&bound, Some(5)).unwrap_err().status, 403);
        let free = Principal {
            name: "r".into(),
            roles: vec![Role::Review],
            juror: None,
        };
        assert_eq!(juror_for(&free, Some(5)).unwrap(), Some(5));
        assert_eq!(juror_for(&free, None).unwrap(), None);
    }
}
