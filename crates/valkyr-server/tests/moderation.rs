//! Moderation, guard signals, rate limits, the event stream and state
//! checks end to end over HTTP.

mod common;

use common::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use valkyr_server::types::{GuardPayload, GuardSignal};

fn ban_body(player: u64, kind: &str, extra: Value) -> Value {
    let mut b = json!({"player": player, "kind": kind, "reason": "speed hack"});
    for (k, v) in extra.as_object().unwrap() {
        b[k] = v.clone();
    }
    b
}

#[test]
fn ban_lifecycle_with_idempotency() {
    let (srv, _clock) = start_clock("");
    let body = ban_body(
        7,
        "permanent",
        json!({"scope": "game:arena", "replay_ids": ["r1"]}),
    );
    let idem = [("Idempotency-Key", "ban-7-a")];
    let r = call_with(&srv, "POST", "/v1/bans", MODERATOR, Some(&body), &idem);
    assert_eq!(r.status, 201, "{}", r.text());
    let ban = json(&r);
    assert_eq!(ban["status"], "active");
    let id = ban["id"].as_u64().unwrap();

    // Same key, same request: the stored response, no second ban.
    let again = call_with(&srv, "POST", "/v1/bans", MODERATOR, Some(&body), &idem);
    assert_eq!(again.status, 201);
    assert_eq!(header(&again, "idempotent-replayed"), Some("true"));
    assert_eq!(json(&again)["id"], id);
    // Same key, different request.
    let other = ban_body(8, "permanent", json!({}));
    let r = call_with(&srv, "POST", "/v1/bans", MODERATOR, Some(&other), &idem);
    assert_eq!(r.status, 422);
    assert_eq!(json(&r)["error"]["code"], "idempotency_key_reused");

    // Roles: ingest cannot ban.
    let (s, _) = call(&srv, "POST", "/v1/bans", Some(INGEST), Some(&body));
    assert_eq!(s, 403);

    let (s, v) = call(
        &srv,
        "GET",
        &format!("/v1/bans/{id}"),
        Some(MODERATOR),
        None,
    );
    assert_eq!(s, 200);
    assert_eq!(v["evidence"]["replay_ids"], json!(["r1"]));
    let (_, list) = call(&srv, "GET", "/v1/bans?player=7", Some(MODERATOR), None);
    assert_eq!(list["bans"].as_array().unwrap().len(), 1);
    assert!(
        list["bans"][0].get("evidence").is_none(),
        "lists carry no evidence"
    );

    let (_, st) = call(
        &srv,
        "GET",
        "/v1/players/7/standing?scope=game:arena",
        Some(READ),
        None,
    );
    assert_eq!(st["banned"], true);
    assert_eq!(st["allowed"], false);
    let (_, st) = call(
        &srv,
        "GET",
        "/v1/players/7/standing?scope=game:other",
        Some(READ),
        None,
    );
    assert_eq!(st["banned"], false, "scoped ban does not apply elsewhere");

    // The ban is enforced through the action queue.
    let (_, acts) = call(&srv, "GET", "/v1/actions", Some(INGEST), None);
    assert!(acts["actions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["player"] == 7 && a["action"] == "ban"));

    let (s, v) = call(
        &srv,
        "DELETE",
        &format!("/v1/bans/{id}?reason=mistake"),
        Some(MODERATOR),
        None,
    );
    assert_eq!(s, 200);
    assert_eq!(v["status"], "revoked");
    assert_eq!(v["end_reason"], "mistake");
    let (s, _) = call(
        &srv,
        "DELETE",
        &format!("/v1/bans/{id}"),
        Some(MODERATOR),
        None,
    );
    assert_eq!(s, 409);
    let (_, st) = call(&srv, "GET", "/v1/players/7/standing", Some(READ), None);
    assert_eq!(st["allowed"], true);

    let (_, audit) = call(&srv, "GET", "/v1/audit", Some(ADMIN), None);
    let actions: Vec<&str> = audit["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect();
    assert!(
        actions.iter().any(|a| a.starts_with("ban.create")),
        "{actions:?}"
    );
    assert!(
        actions.iter().any(|a| a.starts_with("ban.revoke")),
        "{actions:?}"
    );
    srv.shutdown();
}

#[test]
fn temporary_ban_expires() {
    let (srv, clock) = start_clock("");
    let (s, v) = call(
        &srv,
        "POST",
        "/v1/bans",
        Some(MODERATOR),
        Some(&ban_body(7, "temporary", json!({"duration_secs": 60}))),
    );
    assert_eq!(s, 201, "{v}");
    assert_eq!(v["expires_ms"], T0 + 60_000);
    let (s, _) = call(
        &srv,
        "POST",
        "/v1/bans",
        Some(MODERATOR),
        Some(&ban_body(8, "temporary", json!({}))),
    );
    assert_eq!(s, 400, "temporary needs a duration");
    let (_, st) = call(&srv, "GET", "/v1/players/7/standing", Some(INGEST), None);
    assert_eq!(st["banned"], true);
    clock.store(T0 + 61_000, Ordering::SeqCst);
    let (_, st) = call(&srv, "GET", "/v1/players/7/standing", Some(INGEST), None);
    assert_eq!(st["banned"], false);
    let (_, v) = call(
        &srv,
        "GET",
        "/v1/bans?status=expired",
        Some(MODERATOR),
        None,
    );
    assert_eq!(v["bans"][0]["status"], "expired");
    srv.shutdown();
}

#[test]
fn ban_wave_delays_activation() {
    let (srv, clock) = start_clock(
        "[bans]\nwave_mode = \"delay\"\nwave_delay_secs = 3600\nwave_jitter_secs = 0\n",
    );
    let (s, v) = call(
        &srv,
        "POST",
        "/v1/bans",
        Some(MODERATOR),
        Some(&ban_body(7, "permanent", json!({"wave": true}))),
    );
    assert_eq!(s, 201, "{v}");
    assert_eq!(v["status"], "queued");
    assert_eq!(v["activates_ms"], T0 + 3_600_000);
    let (_, st) = call(&srv, "GET", "/v1/players/7/standing", Some(READ), None);
    assert_eq!(st["banned"], false, "queued bans stay hidden");
    let (_, w) = call(&srv, "GET", "/v1/waves", Some(MODERATOR), None);
    assert_eq!(w["mode"], "delay");
    assert_eq!(w["queued"].as_array().unwrap().len(), 1);

    clock.store(T0 + 3_600_001, Ordering::SeqCst);
    let (_, st) = call(&srv, "GET", "/v1/players/7/standing", Some(READ), None);
    assert_eq!(st["banned"], true);
    let (_, w) = call(&srv, "GET", "/v1/waves", Some(MODERATOR), None);
    assert!(w["queued"].as_array().unwrap().is_empty());
    assert_eq!(w["history"][0]["bans"], json!([v["id"]]));

    // A manual wave (admin only) activates the rest at once.
    call(
        &srv,
        "POST",
        "/v1/bans",
        Some(MODERATOR),
        Some(&ban_body(8, "permanent", json!({"wave": true}))),
    );
    let (s, _) = call(&srv, "POST", "/v1/waves/run", Some(MODERATOR), None);
    assert_eq!(s, 403);
    let (s, wave) = call(&srv, "POST", "/v1/waves/run", Some(ADMIN), None);
    assert_eq!(s, 200);
    assert_eq!(wave["trigger"], "manual");
    assert_eq!(wave["bans"].as_array().unwrap().len(), 1);
    srv.shutdown();
}

#[test]
fn appeal_overturn_lifts_the_ban_and_clears_trust() {
    let (srv, _clock) = start_clock(FAST_POLICY);
    let (s, _) = call(
        &srv,
        "POST",
        "/v1/matches/m1/events",
        Some(INGEST),
        Some(&batch(&cheater_events(7, 40))),
    );
    assert_eq!(s, 200);
    let (_, t) = call(&srv, "GET", "/v1/players/7/trust", Some(READ), None);
    assert!(t["total_flags"].as_u64().unwrap() > 0);
    let (_, ban) = call(
        &srv,
        "POST",
        "/v1/bans",
        Some(MODERATOR),
        Some(&ban_body(7, "permanent", json!({}))),
    );
    let ban_id = ban["id"].as_u64().unwrap();
    let path = format!("/v1/bans/{ban_id}/appeals");
    let appeal_body = json!({"filed_by": "player", "statement": "check the replay"});
    let (s, a) = call(&srv, "POST", &path, Some(INGEST), Some(&appeal_body));
    assert_eq!(s, 201, "{a}");
    assert_eq!(a["status"], "open");
    let (s, _) = call(&srv, "POST", &path, Some(INGEST), Some(&appeal_body));
    assert_eq!(s, 409, "one open appeal per ban");
    let (_, list) = call(
        &srv,
        "GET",
        "/v1/appeals?status=open",
        Some(MODERATOR),
        None,
    );
    assert_eq!(list["appeals"].as_array().unwrap().len(), 1);

    let decision = json!({"decision": "overturn", "note": "replay is clean"});
    let (s, d) = call(
        &srv,
        "POST",
        &format!("/v1/appeals/{}/decision", a["id"]),
        Some(MODERATOR),
        Some(&decision),
    );
    assert_eq!(s, 200, "{d}");
    assert_eq!(d["status"], "overturned");
    assert_eq!(d["outcome"]["reviewer"], "moderation");
    let (_, b) = call(
        &srv,
        "GET",
        &format!("/v1/bans/{ban_id}"),
        Some(MODERATOR),
        None,
    );
    assert_eq!(b["status"], "revoked");
    let (_, t) = call(&srv, "GET", "/v1/players/7/trust", Some(READ), None);
    assert_eq!(t["total_flags"], 0, "overturn clears the trust record");
    let (s, _) = call(
        &srv,
        "POST",
        &format!("/v1/appeals/{}/decision", a["id"]),
        Some(MODERATOR),
        Some(&decision),
    );
    assert_eq!(s, 409, "decided once");
    srv.shutdown();
}

#[test]
fn warnings_kicks_and_links() {
    let salt = "5a".repeat(32);
    let (srv, _clock) = start_clock(&format!("[links]\nenabled = true\nsalt = \"{salt}\"\n"));
    let (s, w) = call(
        &srv,
        "POST",
        "/v1/warnings",
        Some(MODERATOR),
        Some(&json!({"player": 7, "reason": "chat"})),
    );
    assert_eq!(s, 201, "{w}");
    let (s, k) = call(
        &srv,
        "POST",
        "/v1/kicks",
        Some(MODERATOR),
        Some(&json!({"player": 7, "reason": "afk", "match_id": "m1"})),
    );
    assert_eq!(s, 201, "{k}");
    let (_, acts) = call(&srv, "GET", "/v1/actions", Some(INGEST), None);
    assert!(acts["actions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["id"] == k["action_id"]));

    for p in [7, 9] {
        let (s, v) = call(
            &srv,
            "POST",
            "/v1/links",
            Some(INGEST),
            Some(&json!({"player": p, "kind": "device", "token": "dev-1"})),
        );
        assert_eq!(s, 200, "{v}");
    }
    call(
        &srv,
        "POST",
        "/v1/bans",
        Some(MODERATOR),
        Some(&ban_body(7, "permanent", json!({}))),
    );
    let (_, links) = call(&srv, "GET", "/v1/players/9/links", Some(MODERATOR), None);
    assert_eq!(links["links"][0]["account"], 7);
    let (_, st) = call(&srv, "GET", "/v1/players/9/standing", Some(READ), None);
    assert_eq!(st["allowed"], true);
    assert!(st["evasion"]["risk"].as_f64().unwrap() > 0.0);
    assert_eq!(st["evasion"]["linked_banned"][0]["account"], 7);
    assert_eq!(st["warnings"], 0);
    let (_, st7) = call(&srv, "GET", "/v1/players/7/standing", Some(READ), None);
    assert_eq!(st7["warnings"], 1);
    srv.shutdown();
}

#[test]
fn rate_limit_answers_429_with_retry_after() {
    let (srv, clock) = start_clock("rate_per_sec = 1.0\nrate_burst = 2.0\n");
    for _ in 0..2 {
        let (s, _) = call(&srv, "GET", "/v1/players/7/trust", Some(READ), None);
        assert_eq!(s, 200);
    }
    let r = call_with(&srv, "GET", "/v1/players/7/trust", READ, None, &[]);
    assert_eq!(r.status, 429);
    assert_eq!(header(&r, "retry-after"), Some("1"));
    assert_eq!(json(&r)["error"]["code"], "rate_limited");
    // Buckets are per key.
    let (s, _) = call(&srv, "GET", "/v1/players/7/trust", Some(ADMIN), None);
    assert_eq!(s, 200);
    clock.store(T0 + 1_000, Ordering::SeqCst);
    let (s, _) = call(&srv, "GET", "/v1/players/7/trust", Some(READ), None);
    assert_eq!(s, 200, "refilled");
    srv.shutdown();
}

/// Reads from an SSE connection until `needle` shows up.
fn read_until(s: &mut TcpStream, needle: &str, timeout: Duration) -> String {
    let start = Instant::now();
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    while start.elapsed() < timeout {
        match s.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if String::from_utf8_lossy(&buf).contains(needle) {
                    break;
                }
            }
            Err(_) => {}
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

fn open_stream(srv: &valkyr_server::Running, query: &str, key: &str) -> TcpStream {
    let mut s = TcpStream::connect(srv.addr()).unwrap();
    s.set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    write!(
        s,
        "GET /v1/stream{query} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {key}\r\nAccept: text/event-stream\r\n\r\n"
    )
    .unwrap();
    s
}

#[test]
fn stream_delivers_verdicts() {
    let srv = start(&format!(
        "{FAST_POLICY}\n[stream]\nmax_clients = 1\nheartbeat_secs = 1\n"
    ));
    let mut s = open_stream(&srv, "?types=verdict,ban&player=7", READ);
    let head = read_until(&mut s, "retry:", Duration::from_secs(10));
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("text/event-stream"));
    // The cap is one stream.
    let mut second = open_stream(&srv, "", READ);
    let r = read_until(&mut second, "\r\n\r\n", Duration::from_secs(10));
    assert!(r.starts_with("HTTP/1.1 503"), "{r}");
    // Wrong role.
    let mut third = open_stream(&srv, "", INGEST);
    let r = read_until(&mut third, "\r\n\r\n", Duration::from_secs(10));
    assert!(r.starts_with("HTTP/1.1 403"), "{r}");

    let (st, _) = call(
        &srv,
        "POST",
        "/v1/matches/m1/events",
        Some(INGEST),
        Some(&batch(&cheater_events(8, 40))),
    );
    assert_eq!(st, 200);
    let (st, _) = call(
        &srv,
        "POST",
        "/v1/matches/m1/events",
        Some(INGEST),
        Some(&batch(&cheater_events(7, 40))),
    );
    assert_eq!(st, 200);
    let got = read_until(&mut s, "event: verdict", Duration::from_secs(10));
    assert!(got.contains("event: verdict"), "{got}");
    let data = got
        .lines()
        .find(|l| l.starts_with("data: ") && l.contains("\"verdict\""))
        .unwrap();
    let env: Value = serde_json::from_str(&data[6..]).unwrap();
    assert_eq!(env["type"], "verdict");
    assert_eq!(env["data"]["verdict"]["player"], 7, "player filter");
    let keep = read_until(&mut s, ": keepalive", Duration::from_secs(5));
    assert!(keep.contains(": keepalive"), "heartbeat");
    drop(s);
    srv.shutdown();
}

fn guard_key() -> ed25519_dalek::SigningKey {
    ed25519_dalek::SigningKey::from_bytes(&[7u8; 32])
}

fn guard_config(strong: &str) -> String {
    let pk = valkyr_server::hex::encode(guard_key().verifying_key().as_bytes());
    format!("[guard]\nenabled = true\nstrong = [{strong}]\n[[guard.keys]]\nid = \"studio-1\"\npublic_key = \"{pk}\"\n")
}

fn payload(seq: u64, sent_ms: u64, types: &[&str]) -> GuardPayload {
    GuardPayload {
        version: 1,
        game: Some("arena".into()),
        session_id: None,
        player: Some(7),
        seq,
        sent_ms,
        signals: types
            .iter()
            .map(|t| GuardSignal {
                kind: t.to_string(),
                count: 3,
                detail: Some("test".into()),
                observed_ms: None,
            })
            .collect(),
    }
}

#[test]
fn guard_signatures_are_verified() {
    let (srv, _clock) = start_clock(&guard_config(""));
    let env = valkyr_server::guard::sign(
        &guard_key(),
        "studio-1",
        &payload(1, T0, &["injected_code", "debugger", "made_up"]),
    );
    let body = serde_json::to_value(&env).unwrap();
    let (s, v) = call(&srv, "POST", "/v1/guard/signals", Some(INGEST), Some(&body));
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["player"], 7);
    assert_eq!(v["accepted"], 2);
    assert_eq!(v["ignored"], json!(["made_up"]));
    for verdict in v["verdicts"].as_array().unwrap() {
        let a = verdict["action"].as_str().unwrap();
        assert!(
            matches!(a, "none" | "log" | "review"),
            "client signals alone never enforce: {a}"
        );
    }
    let (_, t) = call(&srv, "GET", "/v1/players/7/trust", Some(READ), None);
    assert!(t["rules"]
        .to_string()
        .contains("client.guard.injected_code"));

    // Replay of the same envelope.
    let (s, v) = call(&srv, "POST", "/v1/guard/signals", Some(INGEST), Some(&body));
    assert_eq!(
        (s, v["error"]["code"].as_str()),
        (409, Some("replayed_signal"))
    );
    // Tampered payload with the old signature.
    let mut bad = env.clone();
    bad.payload = bad.payload.replace("\"seq\":1", "\"seq\":2");
    let (s, v) = call(
        &srv,
        "POST",
        "/v1/guard/signals",
        Some(INGEST),
        Some(&serde_json::to_value(&bad).unwrap()),
    );
    assert_eq!(
        (s, v["error"]["code"].as_str()),
        (401, Some("bad_signature"))
    );
    // Signed by another key.
    let other = ed25519_dalek::SigningKey::from_bytes(&[9u8; 32]);
    let forged = valkyr_server::guard::sign(&other, "studio-1", &payload(5, T0, &["debugger"]));
    let (s, _) = call(
        &srv,
        "POST",
        "/v1/guard/signals",
        Some(INGEST),
        Some(&serde_json::to_value(&forged).unwrap()),
    );
    assert_eq!(s, 401);
    let unknown =
        valkyr_server::guard::sign(&guard_key(), "nobody", &payload(6, T0, &["debugger"]));
    let (s, v) = call(
        &srv,
        "POST",
        "/v1/guard/signals",
        Some(INGEST),
        Some(&serde_json::to_value(&unknown).unwrap()),
    );
    assert_eq!(
        (s, v["error"]["code"].as_str()),
        (401, Some("unknown_guard_key"))
    );
    // Stale clock.
    let stale = valkyr_server::guard::sign(
        &guard_key(),
        "studio-1",
        &payload(7, T0 - 3_600_000, &["debugger"]),
    );
    let (s, v) = call(
        &srv,
        "POST",
        "/v1/guard/signals",
        Some(INGEST),
        Some(&serde_json::to_value(&stale).unwrap()),
    );
    assert_eq!(
        (s, v["error"]["code"].as_str()),
        (400, Some("stale_signal"))
    );
    // Read keys cannot submit.
    let (s, _) = call(&srv, "POST", "/v1/guard/signals", Some(READ), Some(&body));
    assert_eq!(s, 403);
    srv.shutdown();
}

#[test]
fn guard_disabled_by_default() {
    let (srv, _clock) = start_clock("");
    let env = valkyr_server::guard::sign(&guard_key(), "studio-1", &payload(1, T0, &["debugger"]));
    let (s, v) = call(
        &srv,
        "POST",
        "/v1/guard/signals",
        Some(INGEST),
        Some(&serde_json::to_value(&env).unwrap()),
    );
    assert_eq!(
        (s, v["error"]["code"].as_str()),
        (409, Some("guard_disabled"))
    );
    srv.shutdown();
}

#[test]
fn state_mismatch_flags() {
    let (srv, _clock) = start_clock("");
    let events: Vec<Value> = (0..3)
        .map(|i| {
            json!({"type": "state", "player": 7, "server_time_ms": 1000 + i * 500, "key": "gold",
                   "client_value": 900.0, "server_value": 350.0})
        })
        .chain(std::iter::once(
            json!({"type": "state", "player": 8, "server_time_ms": 3000, "key": "hp",
            "server_value": 250.0, "min": 0.0, "max": 100.0}),
        ))
        .collect();
    let (s, v) = call(
        &srv,
        "POST",
        "/v1/matches/m1/events",
        Some(INGEST),
        Some(&json!({"events": events})),
    );
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["accepted"], 4);
    let rules = |p: u64| {
        let (_, t) = call(
            &srv,
            "GET",
            &format!("/v1/players/{p}/trust"),
            Some(READ),
            None,
        );
        t["rules"].to_string()
    };
    assert!(rules(7).contains("state.mismatch"), "{}", rules(7));
    assert!(rules(8).contains("state.bounds"), "{}", rules(8));
    // An honest report flags nothing.
    let ok = json!({"events": [{"type": "state", "player": 9, "server_time_ms": 1000, "key": "gold",
                                 "client_value": 350.0, "server_value": 350.0}]});
    call(
        &srv,
        "POST",
        "/v1/matches/m1/events",
        Some(INGEST),
        Some(&ok),
    );
    let (_, t) = call(&srv, "GET", "/v1/players/9/trust", Some(READ), None);
    assert_eq!(t["total_flags"], 0);
    srv.shutdown();
}
