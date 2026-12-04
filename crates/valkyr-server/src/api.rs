//! HTTP routing, authentication and JSON encoding, independent of the
//! transport: [`dispatch`] turns an [`ApiRequest`] into a [`Reply`].

use crate::auth::{AuthError, Principal, Role};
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
            body: body.to_vec(),
        }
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
        Reply::json(
            e.status,
            &ErrorBody {
                error: ErrorDetail {
                    code: e.code.to_string(),
                    message: e.message.clone(),
                },
            },
        )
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
    if !p.has(role) {
        return Err(ApiError::forbidden(format!(
            "this key lacks the '{}' role",
            role.as_str()
        )));
    }
    Ok(p)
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

/// Handles one request.
pub fn dispatch(app: &App, req: &ApiRequest) -> Reply {
    let reply = match route(app, req) {
        Ok(r) => r,
        Err(e) => Reply::error(&e),
    };
    app.metrics.add_request(reply.status);
    reply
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
