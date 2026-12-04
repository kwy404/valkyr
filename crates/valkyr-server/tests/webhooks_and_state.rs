//! Webhook delivery (signature, retry on 500, filters, discord format) and
//! state persistence across restarts.

mod common;

use common::*;
use serde_json::{json, Value};
use std::time::Duration;
use valkyr_server::signature::{verify_signature, DEFAULT_TOLERANCE_MS};
use valkyr_server::types::*;

#[test]
fn delivery_is_signed_and_retried_on_500() {
    // First answer 500, then 200.
    let recv = Receiver::start(vec![500, 200]);
    let srv = start(&format!(
        "{FAST_POLICY}\n[[webhooks]]\nname = \"mod\"\nurl = \"{}\"\nsecret = \"{SECRET}\"\n\
         events = [\"action\"]\nmin_action = \"kick\"\nretry_base_ms = 50\nmax_attempts = 4",
        recv.url
    ));
    let (s, _) = call(
        &srv,
        "POST",
        "/v1/matches/w1/events",
        Some(INGEST),
        Some(&batch(&cheater_events(7, 40))),
    );
    assert_eq!(s, 200);
    let got = recv.wait_for(2, Duration::from_secs(10));
    assert_eq!(got.len(), 2, "expected the first attempt and one retry");
    assert_eq!(got[0].status_sent, 500);
    assert_eq!(got[1].status_sent, 200);
    // Same event and delivery id on the retry, fresh signature.
    assert_eq!(got[0].body, got[1].body);
    assert_eq!(
        got[0].header("Valkyr-Delivery"),
        got[1].header("Valkyr-Delivery")
    );
    for r in &got {
        assert_eq!(r.header("Content-Type"), Some("application/json"));
        assert_eq!(r.header("Valkyr-Event"), Some("action"));
        assert!(r.header("Valkyr-Delivery").unwrap().starts_with("dlv_"));
        let sig = r.header("Valkyr-Signature").unwrap();
        assert!(sig.starts_with("t="));
        verify_signature(
            SECRET.as_bytes(),
            sig,
            &r.body,
            valkyr_server::now_ms(),
            DEFAULT_TOLERANCE_MS,
        )
        .expect("valid signature");
        // Tampered body fails.
        let mut b = r.body.clone();
        b.push(b' ');
        assert!(verify_signature(
            SECRET.as_bytes(),
            sig,
            &b,
            valkyr_server::now_ms(),
            DEFAULT_TOLERANCE_MS
        )
        .is_err());
    }
    let env: WebhookEnvelope<ActionItem> = serde_json::from_slice(&got[1].body).unwrap();
    assert_eq!(env.kind, "action");
    assert!(env.id.starts_with("evt_"));
    assert_eq!(env.data.player, 7);
    assert_eq!(env.data.action, valkyr_core::Action::Kick);
    // Only `action` events were subscribed: no verdict deliveries arrive.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(recv.got.lock().unwrap().len(), 2);
    let m = raw(&srv, "GET", "/metrics", None, None).text();
    assert!(
        m.contains("valkyr_webhook_deliveries_total{status=\"ok\"} 1"),
        "{m}"
    );
}

#[test]
fn gives_up_after_max_attempts_and_skips_4xx_retries() {
    let always_500 = Receiver::start(vec![500]);
    let always_400 = Receiver::start(vec![400]);
    let srv = start(&format!(
        "{FAST_POLICY}\n\
         [[webhooks]]\nurl = \"{}\"\nsecret = \"{SECRET}\"\nevents = [\"action\"]\nretry_base_ms = 20\nmax_attempts = 3\n\
         [[webhooks]]\nurl = \"{}\"\nsecret = \"{SECRET}\"\nevents = [\"action\"]\nretry_base_ms = 20\nmax_attempts = 3",
        always_500.url, always_400.url
    ));
    call(
        &srv,
        "POST",
        "/v1/matches/w2/events",
        Some(INGEST),
        Some(&batch(&cheater_events(7, 40))),
    );
    assert_eq!(always_500.wait_for(3, Duration::from_secs(10)).len(), 3);
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(
        always_500.got.lock().unwrap().len(),
        3,
        "no attempt past max_attempts"
    );
    assert_eq!(always_400.got.lock().unwrap().len(), 1, "4xx is final");
    assert_eq!(srv.app().metrics.webhook_failed(), 2);
}

#[test]
fn verdict_filter_and_discord_format() {
    let recv = Receiver::start(vec![204]);
    let srv = start(&format!(
        "{FAST_POLICY}\n[[webhooks]]\nurl = \"{}\"\nsecret = \"{SECRET}\"\nevents = [\"verdict\"]\n\
         min_action = \"kick\"\nformat = \"discord\"",
        recv.url
    ));
    let (_, v) = call(
        &srv,
        "POST",
        "/v1/matches/w3/events",
        Some(INGEST),
        Some(&batch(&cheater_events(7, 40))),
    );
    let r: EventsResponse = serde_json::from_value(v).unwrap();
    let kicks = r
        .verdicts
        .iter()
        .filter(|v| v.action >= valkyr_core::Action::Kick)
        .count();
    assert!(
        kicks >= 1 && kicks < r.verdicts.len(),
        "need verdicts below and above min_action"
    );
    let got = recv.wait_for(kicks, Duration::from_secs(10));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        recv.got.lock().unwrap().len(),
        kicks,
        "verdicts below min_action are filtered"
    );
    let body: Value = serde_json::from_slice(&got[0].body).unwrap();
    assert!(body["content"].as_str().unwrap().contains("player 7"));
    assert!(body["embeds"][0]["title"]
        .as_str()
        .unwrap()
        .starts_with("Verdict: "));
    let sig = got[0].header("Valkyr-Signature").unwrap();
    verify_signature(
        SECRET.as_bytes(),
        sig,
        &got[0].body,
        valkyr_server::now_ms(),
        DEFAULT_TOLERANCE_MS,
    )
    .unwrap();
}

#[test]
fn state_survives_restart_sqlite() {
    restart_roundtrip("[storage]\nbackend = \"sqlite\"\n", &["valkyr.db"]);
}

#[test]
fn state_survives_restart_files() {
    restart_roundtrip(
        "[storage]\nbackend = \"files\"\n",
        &[
            "ledger.json",
            "history.json",
            "moderation.json",
            "population.json",
            "review.json",
            "meta.json",
            "audit.jsonl",
        ],
    );
}

/// Runs against PostgreSQL when VALKYR_TEST_PG_URL is set, in a schema of
/// its own.
#[test]
fn state_survives_restart_postgres() {
    let Ok(url) = std::env::var("VALKYR_TEST_PG_URL") else {
        eprintln!("VALKYR_TEST_PG_URL not set, skipping");
        return;
    };
    let schema = format!("valkyr_test_{}", valkyr_server::hex::random_hex(6).unwrap());
    restart_roundtrip(
        &format!("[storage]\nbackend = \"postgres\"\nurl = \"{url}\"\nschema = \"{schema}\"\n"),
        &[],
    );
}

fn restart_roundtrip(storage: &str, files: &[&str]) {
    let dir = temp_dir("state");
    let extra = format!(
        "state_dir = '{}'\n[review]\njurors_per_case = 1\nmin_votes = 1\n{FAST_POLICY}\n{storage}",
        dir.display()
    );
    let probability;
    {
        let srv = start(&extra);
        call(
            &srv,
            "POST",
            "/v1/matches/s1/events",
            Some(INGEST),
            Some(&batch(&cheater_events(7, 40))),
        );
        call(&srv, "POST", "/v1/matches/s1/end", Some(INGEST), None);
        call(
            &srv,
            "POST",
            "/v1/review/jurors",
            Some(ADMIN),
            Some(&json!({"id": 1, "weight": 1.0})),
        );
        let (s, _) = call(
            &srv,
            "POST",
            "/v1/review/cases",
            Some(ADMIN),
            Some(&json!({"player": 7})),
        );
        assert_eq!(s, 200);
        let (_, v) = call(&srv, "GET", "/v1/players/7/trust", Some(READ), None);
        probability = v["probability"].as_f64().unwrap();
        assert!(probability > 0.5);
        let (s, _) = call(
            &srv,
            "POST",
            "/v1/bans",
            Some(MODERATOR),
            Some(&json!({"player": 9, "kind": "permanent", "reason": "aimbot", "scope": "game:a"})),
        );
        assert_eq!(s, 201);
        srv.shutdown();
    }
    for f in files {
        assert!(dir.join(f).exists(), "{f} missing");
    }
    let srv = start(&extra);
    let (_, v) = call(&srv, "GET", "/v1/players/7/trust", Some(READ), None);
    let p2 = v["probability"].as_f64().unwrap();
    assert!(
        p2 > 0.5 && p2 <= probability + 1e-9,
        "{p2} vs {probability}"
    );
    let (_, v) = call(&srv, "GET", "/v1/review/cases", Some(JUROR1), None);
    assert_eq!(v["cases"].as_array().unwrap().len(), 1);
    let id = v["cases"][0]["id"].as_u64().unwrap();
    let (_, v) = call(
        &srv,
        "GET",
        &format!("/v1/review/cases/{id}"),
        Some(JUROR1),
        None,
    );
    assert!(
        v["evidence"]["flags"].as_array().unwrap().len() >= 2,
        "evidence snapshot persisted"
    );
    // Action ids keep increasing after a restart.
    call(&srv, "POST", "/v1/players/7/clear", Some(ADMIN), None);
    call(
        &srv,
        "POST",
        "/v1/matches/s2/events",
        Some(INGEST),
        Some(&batch(&cheater_events(7, 40))),
    );
    let (_, v) = call(&srv, "GET", "/v1/actions?since=1", Some(INGEST), None);
    assert!(v["actions"][0]["id"].as_u64().unwrap() >= 2, "{v}");
    let (_, v) = call(&srv, "GET", "/v1/audit?limit=1000", Some(ADMIN), None);
    let starts = v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["action"] == "server.start")
        .count();
    assert_eq!(starts, 2, "audit tail reloaded from disk");
    let (_, v) = call(&srv, "GET", "/v1/bans?player=9", Some(MODERATOR), None);
    assert_eq!(v["bans"][0]["reason"], "aimbot", "bans persisted");
    let (_, v) = call(&srv, "GET", "/v1/players/7/verdicts", Some(READ), None);
    assert!(
        !v["verdicts"].as_array().unwrap().is_empty(),
        "verdict history persisted"
    );
    let (s, v) = call(
        &srv,
        "POST",
        "/v1/bans",
        Some(MODERATOR),
        Some(&json!({"player": 10, "kind": "permanent", "reason": "x"})),
    );
    assert_eq!(s, 201);
    assert!(
        v["id"].as_u64().unwrap() >= 2,
        "ban ids continue after a restart"
    );
    srv.shutdown();
    let _ = std::fs::remove_dir_all(dir);
}
