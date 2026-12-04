//! End to end tests of the HTTP API against a server on 127.0.0.1:0.

mod common;

use common::*;
use serde_json::{json, Value};
use valkyr_client::{ClientConfig, ClientSession, Hex32, Signals};
use valkyr_core::{Event, MatchEnd, TrustReport, Verdict};
use valkyr_server::types::*;

#[test]
fn health_and_auth() {
    let srv = start("");
    let (s, v) = call(&srv, "GET", "/v1/health", None, None);
    assert_eq!(s, 200);
    assert_eq!(v["status"], "ok");
    assert_eq!(v["version"], valkyr_server::VERSION);
    let h: Health = serde_json::from_value(v).unwrap();
    assert_eq!(h.matches, 0);

    let (s, v) = call(&srv, "GET", "/v1/players/7/trust", None, None);
    assert_eq!(s, 401);
    assert_eq!(v["error"]["code"], "unauthorized");
    let (s, _) = call(
        &srv,
        "GET",
        "/v1/players/7/trust",
        Some("wrong-key-0123456789"),
        None,
    );
    assert_eq!(s, 401);
    let (s, v) = call(&srv, "GET", "/v1/players/7/trust", Some(INGEST), None);
    assert_eq!(s, 403);
    assert_eq!(v["error"]["code"], "forbidden");
    let (s, v) = call(&srv, "GET", "/v1/players/7/trust", Some(READ), None);
    assert_eq!(s, 200);
    let t: TrustReport = serde_json::from_value(v).unwrap();
    assert_eq!(t.player, 7);
    assert_eq!(t.total_flags, 0);
    // Admin can do everything.
    assert_eq!(
        call(&srv, "GET", "/v1/players/7/trust", Some(ADMIN), None).0,
        200
    );
    // Read keys cannot ingest.
    let (s, _) = call(
        &srv,
        "POST",
        "/v1/matches/m/events",
        Some(READ),
        Some(&json!({"events": []})),
    );
    assert_eq!(s, 403);
}

#[test]
fn routing_errors_and_limits() {
    let srv = start("max_body_bytes = 2048\nmax_events_per_batch = 3");
    let (s, v) = call(&srv, "GET", "/v1/nope", None, None);
    assert_eq!((s, v["error"]["code"].as_str()), (404, Some("not_found")));
    let r = raw(&srv, "DELETE", "/v1/health", None, None);
    assert_eq!(r.status, 405);
    assert!(r.headers.iter().any(|(k, v)| k == "allow" && v == "GET"));
    let (s, v) = call(&srv, "GET", "/v1/players/abc/trust", Some(READ), None);
    assert_eq!((s, v["error"]["code"].as_str()), (400, Some("bad_request")));
    let r = raw(
        &srv,
        "POST",
        "/v1/matches/m1/events",
        Some(INGEST),
        Some(b"{not json"),
    );
    assert_eq!(r.status, 400);
    assert!(r.text().contains("invalid_json"));
    let big = vec![b' '; 4096];
    let r = raw(
        &srv,
        "POST",
        "/v1/matches/m1/events",
        Some(INGEST),
        Some(&big),
    );
    assert_eq!(r.status, 413);
    assert!(r.text().contains("body_too_large"));
    let (s, v) = call(
        &srv,
        "POST",
        "/v1/matches/m1/events",
        Some(INGEST),
        Some(&batch(&honest_events(1, 4))),
    );
    assert_eq!(
        (s, v["error"]["code"].as_str()),
        (413, Some("batch_too_large"))
    );
    let (s, v) = call(
        &srv,
        "POST",
        "/v1/matches/bad%20id/events",
        Some(INGEST),
        Some(&json!({"events": []})),
    );
    assert_eq!(
        (s, v["error"]["code"].as_str()),
        (400, Some("invalid_match_id"))
    );
    let (s, v) = call(
        &srv,
        "POST",
        "/v1/matches/m1/events",
        Some(INGEST),
        Some(&json!({"events": [{"type": "warp"}]})),
    );
    assert_eq!(
        (s, v["error"]["code"].as_str()),
        (400, Some("invalid_json"))
    );
    // Every error has the documented shape and security headers are set.
    let r = raw(&srv, "GET", "/v1/nope", None, None);
    let e: ErrorBody = serde_json::from_slice(&r.body).unwrap();
    assert!(!e.error.message.is_empty());
    assert!(r
        .headers
        .iter()
        .any(|(k, v)| k == "x-content-type-options" && v == "nosniff"));
    assert!(r
        .headers
        .iter()
        .any(|(k, v)| k == "content-type" && v == "application/json"));
}

#[test]
fn telemetry_verdicts_actions_and_trust_across_matches() {
    let srv = start(FAST_POLICY);
    // World first: creates the match.
    let world = json!({"colliders": [{"min": {"x": 50, "y": 0, "z": -1}, "max": {"x": 51, "y": 3, "z": 1}}], "occluders": [], "floor_y": 0.0});
    let (s, _) = call(
        &srv,
        "PUT",
        "/v1/matches/m1/world",
        Some(INGEST),
        Some(&world),
    );
    assert_eq!(s, 204);

    let mut events = cheater_events(7, 40);
    events.extend(honest_events(8, 40));
    let (s, v) = call(
        &srv,
        "POST",
        "/v1/matches/m1/events",
        Some(INGEST),
        Some(&batch(&events)),
    );
    assert_eq!(s, 200, "{v}");
    let r: EventsResponse = serde_json::from_value(v).unwrap();
    assert_eq!(r.accepted, 80);
    assert!(!r.verdicts.is_empty());
    assert!(
        r.verdicts.iter().all(|v| v.player == 7),
        "honest player flagged"
    );
    let rules: Vec<&str> = r
        .verdicts
        .iter()
        .flat_map(|v| v.flags.iter().map(|f| f.rule.as_str()))
        .collect();
    assert!(rules.contains(&"movement.speed"), "{rules:?}");
    assert!(rules.contains(&"view.pitch"), "{rules:?}");
    let last = r.verdicts.last().unwrap();
    assert!(last.action >= valkyr_core::Action::Kick, "{last:?}");

    let (_, h) = call(&srv, "GET", "/v1/health", None, None);
    assert_eq!(h["matches"], 1);

    // Verdict history, newest first, limit honoured.
    let (s, v) = call(
        &srv,
        "GET",
        "/v1/players/7/verdicts?limit=2",
        Some(READ),
        None,
    );
    assert_eq!(s, 200);
    let vr: VerdictsResponse = serde_json::from_value(v).unwrap();
    assert_eq!(vr.verdicts.len(), 2);
    assert_eq!(&vr.verdicts[0], last);

    // Evidence bundle.
    let (_, v) = call(&srv, "GET", "/v1/players/7/evidence", Some(READ), None);
    let b: valkyr_core::EvidenceBundle = serde_json::from_value(v).unwrap();
    assert_eq!(b.format, "valkyr-evidence-v1");
    assert!(b.flags.len() >= 2);

    // Action queue with cursor: one kick queued (dedup within cooldown).
    let (s, v) = call(
        &srv,
        "GET",
        "/v1/actions?since=0&limit=100",
        Some(INGEST),
        None,
    );
    assert_eq!(s, 200);
    let a: ActionsResponse = serde_json::from_value(v).unwrap();
    assert_eq!(a.actions.len(), 1, "{a:?}");
    assert_eq!(a.actions[0].player, 7);
    assert_eq!(a.actions[0].match_id.as_deref(), Some("m1"));
    assert_eq!(a.cursor, a.actions[0].id);
    let (_, v) = call(
        &srv,
        "GET",
        &format!("/v1/actions?since={}", a.cursor),
        Some(INGEST),
        None,
    );
    let a2: ActionsResponse = serde_json::from_value(v).unwrap();
    assert!(a2.actions.is_empty());
    assert_eq!(a2.cursor, a.cursor);
    assert_eq!(call(&srv, "GET", "/v1/actions", Some(READ), None).0, 403);

    // End the match: reports for both players, engine dropped, trust kept.
    let (s, v) = call(&srv, "POST", "/v1/matches/m1/end", Some(INGEST), None);
    assert_eq!(s, 200, "{v}");
    let e: EndResponse = serde_json::from_value(v).unwrap();
    let mut players: Vec<u64> = e.reports.iter().map(|r| r.player).collect();
    players.sort_unstable();
    assert_eq!(players, vec![7, 8]);
    assert_eq!(
        call(&srv, "POST", "/v1/matches/m1/end", Some(INGEST), None).0,
        404
    );
    let (_, h) = call(&srv, "GET", "/v1/health", None, None);
    assert_eq!(h["matches"], 0);
    let (_, v) = call(&srv, "GET", "/v1/players/7/trust", Some(READ), None);
    let t: TrustReport = serde_json::from_value(v).unwrap();
    assert!(t.probability > 0.5, "{t:?}");

    // A second match: the global ledger already distrusts player 7.
    let (_, v) = call(
        &srv,
        "POST",
        "/v1/matches/m2/events",
        Some(INGEST),
        Some(&batch(&cheater_events(7, 6))),
    );
    let r: EventsResponse = serde_json::from_value(v).unwrap();
    assert!(r.verdicts.iter().any(|v| v.probability > 0.5));

    // A match_end inside a batch works too.
    let ev = vec![Event::MatchEnd(MatchEnd {
        server_time_ms: 10_000,
    })];
    assert_eq!(
        call(
            &srv,
            "POST",
            "/v1/matches/m2/events",
            Some(INGEST),
            Some(&batch(&ev))
        )
        .0,
        200
    );

    // Appeal: admin clears the record.
    assert_eq!(
        call(&srv, "POST", "/v1/players/7/clear", Some(READ), None).0,
        403
    );
    assert_eq!(
        call(&srv, "POST", "/v1/players/7/clear", Some(ADMIN), None).0,
        204
    );
    let (_, v) = call(&srv, "GET", "/v1/players/7/trust", Some(READ), None);
    let t: TrustReport = serde_json::from_value(v).unwrap();
    assert_eq!(t.total_flags, 0);
    let (_, v) = call(&srv, "GET", "/v1/players/7/verdicts", Some(READ), None);
    assert_eq!(v["verdicts"], json!([]));

    // Audit log: the clear and the kick are there, newest first.
    let (s, v) = call(&srv, "GET", "/v1/audit?limit=50", Some(ADMIN), None);
    assert_eq!(s, 200);
    let a: AuditResponse = serde_json::from_value(v).unwrap();
    assert_eq!(a.entries[0].action, "player.clear");
    assert_eq!(a.entries[0].actor, "ops");
    assert!(a
        .entries
        .iter()
        .any(|e| e.action == "enforce.kick" && e.target == "player:7"));
    assert!(a.entries.iter().any(|e| e.action == "server.start"));
    assert_eq!(call(&srv, "GET", "/v1/audit", Some(READ), None).0, 403);

    // Metrics.
    let r = raw(&srv, "GET", "/metrics", None, None);
    assert_eq!(r.status, 200);
    let m = r.text();
    assert!(m.contains("valkyr_events_total 88"), "{m}");
    assert!(m.contains("valkyr_flags_total{rule=\"movement.speed\"}"));
    assert!(m.contains("valkyr_verdicts_total{action=\"kick\"}"));
    assert!(m.contains("valkyr_matches_active 1"), "m2 is still live");
    assert!(m.contains("valkyr_ingest_seconds_count 3"));
    assert!(m.contains("valkyr_webhook_deliveries_total{status=\"ok\"} 0"));
}

#[test]
fn metrics_token() {
    let srv = start("metrics_token = \"metrics-token-0123456789\"");
    assert_eq!(raw(&srv, "GET", "/metrics", None, None).status, 401);
    assert_eq!(
        raw(
            &srv,
            "GET",
            "/metrics",
            Some("metrics-token-0123456789"),
            None
        )
        .status,
        200
    );
    // API keys are not metrics tokens.
    assert_eq!(raw(&srv, "GET", "/metrics", Some(ADMIN), None).status, 401);
}

fn verdicts_of(srv: &valkyr_server::Running, player: u64) -> Vec<Verdict> {
    let (_, v) = call(
        srv,
        "GET",
        &format!("/v1/players/{player}/verdicts"),
        Some(READ),
        None,
    );
    serde_json::from_value::<VerdictsResponse>(v)
        .unwrap()
        .verdicts
}

#[test]
fn client_sessions() {
    let srv = start("[client]\nallowed_builds = [\"4242424242424242424242424242424242424242424242424242424242424242\"]");
    let build = Hex32([0x42; 32]);
    let mut client = ClientSession::new(ClientConfig {
        build_hash: build,
        manifest_root: Hex32([0x24; 32]),
        rotate_every: 0,
    })
    .unwrap();
    // Wrong build is rejected at hello.
    let other = ClientSession::new(ClientConfig {
        build_hash: Hex32([1; 32]),
        manifest_root: Hex32([0x24; 32]),
        rotate_every: 0,
    })
    .unwrap();
    let (s, v) = call(
        &srv,
        "POST",
        "/v1/sessions",
        Some(INGEST),
        Some(&json!({"player": 5, "hello": other.hello()})),
    );
    assert_eq!(
        (s, v["error"]["code"].as_str()),
        (400, Some("hello_rejected"))
    );

    let (s, v) = call(
        &srv,
        "POST",
        "/v1/sessions",
        Some(INGEST),
        Some(&json!({"player": 5, "hello": client.hello()})),
    );
    assert_eq!(s, 200, "{v}");
    let sr: SessionResponse = serde_json::from_value(v).unwrap();
    assert_eq!(sr.challenge.session_id, sr.session_id);

    // A clean heartbeat: ok, no verdict.
    client.handle_challenge(&sr.challenge);
    let hb = client.heartbeat(Signals::default(), None).unwrap();
    let path = format!("/v1/sessions/{}/heartbeat", sr.session_id);
    let (s, v) = call(
        &srv,
        "POST",
        &path,
        Some(INGEST),
        Some(&json!({"heartbeat": hb})),
    );
    assert_eq!(s, 200, "{v}");
    let hr: HeartbeatResponse = serde_json::from_value(v).unwrap();
    assert!(hr.report.ok, "{:?}", hr.report);
    assert!(verdicts_of(&srv, 5).is_empty());

    // Replaying the same heartbeat is a protocol problem fed to the ledger.
    let (_, v) = call(
        &srv,
        "POST",
        &path,
        Some(INGEST),
        Some(&json!({"heartbeat": hb})),
    );
    let hr2: HeartbeatResponse = serde_json::from_value(v).unwrap();
    assert!(!hr2.report.ok);
    let vs = verdicts_of(&srv, 5);
    assert_eq!(vs.len(), 1);
    assert_eq!(vs[0].flags[0].rule, "client.problem");

    // A raised tamper signal becomes a client.signal flag.
    client.handle_challenge(&hr2.challenge);
    let signals = Signals {
        debugger: valkyr_client::Check::Detected,
        ..Signals::default()
    };
    let hb = client.heartbeat(signals, None).unwrap();
    let (_, v) = call(
        &srv,
        "POST",
        &path,
        Some(INGEST),
        Some(&json!({"heartbeat": hb})),
    );
    let hr3: HeartbeatResponse = serde_json::from_value(v).unwrap();
    assert!(hr3.report.ok);
    assert_eq!(hr3.report.raised_signals, vec!["debugger".to_string()]);
    let vs = verdicts_of(&srv, 5);
    assert!(
        vs[0].flags.iter().any(|f| f.rule == "client.signal"),
        "{vs:?}"
    );

    let (s, v) = call(
        &srv,
        "POST",
        "/v1/sessions/nope/heartbeat",
        Some(INGEST),
        Some(&json!({"heartbeat": hb})),
    );
    assert_eq!(
        (s, v["error"]["code"].as_str()),
        (404, Some("unknown_session"))
    );
}

#[test]
fn review_jury_flow() {
    let recv = Receiver::start(vec![200]);
    let srv = start(&format!(
        "{FAST_POLICY}\n[review]\njurors_per_case = 3\nmin_votes = 3\n\
         [[webhooks]]\nurl = \"{}\"\nsecret = \"{SECRET}\"\nevents = [\"review.closed\"]\nretry_base_ms = 50",
        recv.url
    ));
    call(
        &srv,
        "POST",
        "/v1/matches/r1/events",
        Some(INGEST),
        Some(&batch(&cheater_events(7, 30))),
    );

    assert_eq!(
        call(
            &srv,
            "POST",
            "/v1/review/jurors",
            Some(JUROR1),
            Some(&json!({"id": 1, "weight": 1.0}))
        )
        .0,
        403
    );
    for id in 1..=3 {
        assert_eq!(
            call(
                &srv,
                "POST",
                "/v1/review/jurors",
                Some(ADMIN),
                Some(&json!({"id": id, "weight": 0.9}))
            )
            .0,
            204
        );
    }
    assert_eq!(
        call(
            &srv,
            "POST",
            "/v1/review/jurors",
            Some(ADMIN),
            Some(&json!({"id": 9, "weight": 2.0}))
        )
        .0,
        400
    );

    let (s, v) = call(
        &srv,
        "POST",
        "/v1/review/cases",
        Some(ADMIN),
        Some(&json!({"player": 7, "gold": null})),
    );
    assert_eq!(s, 200, "{v}");
    let cc: CaseCreated = serde_json::from_value(v).unwrap();
    let mut assigned = cc.assigned.clone();
    assigned.sort_unstable();
    assert_eq!(assigned, vec![1, 2, 3]);
    let id = cc.case_id;

    // Juror 1 (bound key) sees the case without passing ?juror.
    let (s, v) = call(&srv, "GET", "/v1/review/cases", Some(JUROR1), None);
    assert_eq!(s, 200);
    let list: CaseList = serde_json::from_value(v).unwrap();
    assert_eq!(list.cases.len(), 1);
    assert_eq!(list.cases[0].status, CaseStatus::Open);
    assert_eq!(list.cases[0].voted, Some(false));
    // A bound key cannot act as someone else.
    assert_eq!(
        call(&srv, "GET", "/v1/review/cases?juror=2", Some(JUROR1), None).0,
        403
    );
    // An unbound review key must name the juror.
    assert_eq!(
        call(&srv, "GET", "/v1/review/cases", Some(REVIEW_FREE), None).0,
        400
    );
    assert_eq!(
        call(
            &srv,
            "GET",
            "/v1/review/cases?juror=2",
            Some(REVIEW_FREE),
            None
        )
        .0,
        200
    );

    let (s, v) = call(
        &srv,
        "GET",
        &format!("/v1/review/cases/{id}"),
        Some(JUROR1),
        None,
    );
    assert_eq!(s, 200);
    let d: CaseDetail = serde_json::from_value(v.clone()).unwrap();
    assert_eq!(d.case.suspect, 7);
    assert!(d.case.outcome.is_none());
    assert!(v["case"].get("votes").is_none(), "votes must stay hidden");
    assert!(d.evidence.flags.iter().any(|f| f.rule == "movement.speed"));
    assert_eq!(
        call(
            &srv,
            "GET",
            &format!("/v1/review/cases/{id}?juror=99"),
            Some(REVIEW_FREE),
            None
        )
        .0,
        403
    );
    assert_eq!(
        call(&srv, "GET", "/v1/review/cases/999", Some(ADMIN), None).0,
        404
    );

    // Votes.
    assert_eq!(
        call(
            &srv,
            "POST",
            &format!("/v1/review/cases/{id}/votes"),
            Some(JUROR1),
            Some(&json!({"choice": "cheating"}))
        )
        .0,
        204
    );
    let (s, v) = call(
        &srv,
        "POST",
        &format!("/v1/review/cases/{id}/votes"),
        Some(JUROR1),
        Some(&json!({"choice": "clean"})),
    );
    assert_eq!(
        (s, v["error"]["code"].as_str()),
        (409, Some("already_voted"))
    );
    let (s, v) = call(
        &srv,
        "POST",
        &format!("/v1/review/cases/{id}/close"),
        Some(ADMIN),
        None,
    );
    assert_eq!(
        (s, v["error"]["code"].as_str()),
        (409, Some("not_enough_votes"))
    );
    assert_eq!(
        call(
            &srv,
            "POST",
            &format!("/v1/review/cases/{id}/votes"),
            Some(REVIEW_FREE),
            Some(&json!({"juror": 2, "choice": "cheating"}))
        )
        .0,
        204
    );
    assert_eq!(
        call(
            &srv,
            "POST",
            &format!("/v1/review/cases/{id}/votes"),
            Some(REVIEW_FREE),
            Some(&json!({"choice": "cheating"}))
        )
        .0,
        400
    );
    assert_eq!(
        call(
            &srv,
            "POST",
            &format!("/v1/review/cases/{id}/votes"),
            Some(REVIEW_FREE),
            Some(&json!({"juror": 3, "choice": "maybe"}))
        )
        .0,
        400
    );
    assert_eq!(
        call(
            &srv,
            "POST",
            &format!("/v1/review/cases/{id}/votes"),
            Some(ADMIN),
            Some(&json!({"juror": 3, "choice": "unsure"}))
        )
        .0,
        204
    );
    let (_, v) = call(&srv, "GET", "/v1/review/cases", Some(JUROR1), None);
    assert_eq!(v["cases"][0]["voted"], true);

    // Close: outcome, webhook, audit.
    assert_eq!(
        call(
            &srv,
            "POST",
            &format!("/v1/review/cases/{id}/close"),
            Some(JUROR1),
            None
        )
        .0,
        403
    );
    let (s, v) = call(
        &srv,
        "POST",
        &format!("/v1/review/cases/{id}/close"),
        Some(ADMIN),
        None,
    );
    assert_eq!(s, 200, "{v}");
    let out: valkyr_core::review::CaseOutcome = serde_json::from_value(v).unwrap();
    assert_eq!(out.decision, valkyr_core::review::Decision::Guilty);
    assert_eq!(out.votes, 3);
    let (_, v) = call(
        &srv,
        "GET",
        &format!("/v1/review/cases/{id}"),
        Some(JUROR1),
        None,
    );
    assert_eq!(v["case"]["status"], "closed");
    assert_eq!(v["case"]["outcome"]["decision"], "Guilty");
    assert_eq!(
        call(
            &srv,
            "POST",
            &format!("/v1/review/cases/{id}/votes"),
            Some(ADMIN),
            Some(&json!({"juror": 1, "choice": "clean"}))
        )
        .0,
        409
    );

    let got = recv.wait_for(1, std::time::Duration::from_secs(10));
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].header("Valkyr-Event"), Some("review.closed"));
    let env: WebhookEnvelope<ReviewClosedData> = serde_json::from_slice(&got[0].body).unwrap();
    assert_eq!(env.kind, "review.closed");
    assert_eq!(env.data.case_id, id);
    assert_eq!(env.data.suspect, 7);

    let (s, v) = call(&srv, "GET", "/v1/review/collusion", Some(ADMIN), None);
    assert_eq!(s, 200);
    assert!(v["pairs"].is_array());
    assert_eq!(
        call(&srv, "GET", "/v1/review/collusion", Some(JUROR1), None).0,
        403
    );

    // No eligible jurors: juror 1..3 are excluded.
    let (s, v) = call(
        &srv,
        "POST",
        "/v1/review/cases",
        Some(ADMIN),
        Some(&json!({"player": 8, "exclusions": [1, 2, 3]})),
    );
    assert_eq!(
        (s, v["error"]["code"].as_str()),
        (409, Some("no_eligible_jurors"))
    );

    let (_, v) = call(&srv, "GET", "/v1/audit", Some(ADMIN), None);
    let actions: Vec<String> = v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap().to_string())
        .collect();
    for a in ["review.juror", "review.open", "review.vote", "review.close"] {
        assert!(
            actions.iter().any(|x| x == a),
            "{a} missing from {actions:?}"
        );
    }
}

#[test]
fn review_page_is_served() {
    let srv = start("");
    let r = raw(&srv, "GET", "/review", None, None);
    assert_eq!(r.status, 200);
    let ct = r.headers.iter().find(|(k, _)| k == "content-type").unwrap();
    assert!(ct.1.starts_with("text/html"));
    let csp = r
        .headers
        .iter()
        .find(|(k, _)| k == "content-security-policy")
        .unwrap();
    assert!(csp.1.contains("default-src 'none'"));
    assert!(r.text().contains("Review jury"));
}

#[test]
fn cli_review_talks_to_server() {
    let srv = start("[review]\njurors_per_case = 1\nmin_votes = 1");
    call(
        &srv,
        "POST",
        "/v1/review/jurors",
        Some(ADMIN),
        Some(&json!({"id": 1, "weight": 1.0})),
    );
    let (_, v) = call(
        &srv,
        "POST",
        "/v1/review/cases",
        Some(ADMIN),
        Some(&json!({"player": 3})),
    );
    let id = v["case_id"].as_u64().unwrap();
    let run = |args: &[&str]| {
        let mut all: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        all.extend(["--server".to_string(), srv.url()]);
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let code = valkyr_server::cli::run(&all, &mut o, &mut e);
        (
            code,
            String::from_utf8(o).unwrap(),
            String::from_utf8(e).unwrap(),
        )
    };
    let (c, o, e) = run(&["review", "list", "--token", JUROR1]);
    assert_eq!(c, 0, "{e}");
    let list: CaseList = serde_json::from_str(&o).unwrap();
    assert_eq!(list.cases[0].id, id);
    let (c, o, _) = run(&["review", "show", &id.to_string(), "--token", JUROR1]);
    assert_eq!(c, 0);
    assert!(o.contains("valkyr-evidence-v1"));
    let (c, o, _) = run(&[
        "review",
        "vote",
        &id.to_string(),
        "clean",
        "--token",
        JUROR1,
    ]);
    assert_eq!((c, o.trim()), (0, "ok"));
    let (c, o, _) = run(&["review", "close", &id.to_string(), "--token", JUROR1]);
    assert_eq!(c, 1);
    assert!(o.contains("HTTP 403"));
    let (c, o, _) = run(&["review", "close", &id.to_string(), "--token", ADMIN]);
    assert_eq!(c, 0);
    let outcome: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(outcome["decision"], "NotGuilty");
}
