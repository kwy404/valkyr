//! Keeps docs/openapi.json and docs/schemas in sync with the code: every
//! route is documented (and nothing else), and every example parses as the
//! Rust type it describes and serializes back to the documented fields.

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::PathBuf;
use valkyr_client::{Challenge, Heartbeat, HeartbeatReport, Hello, Signals};
use valkyr_core::review::{CaseOutcome, CollusionPair};
use valkyr_core::{
    Event, Evidence, EvidenceBundle, Flag, MatchReport, Policy, TrustReport, Vec3, Verdict, World,
};
use valkyr_server::api::ROUTES;
use valkyr_server::types::*;

fn docs() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs")
}

fn load(rel: &str) -> Value {
    let text = std::fs::read_to_string(docs().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    assert!(!text.contains('\r'), "{rel} must use LF line endings");
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[test]
fn every_route_is_documented_and_nothing_else() {
    let doc = load("openapi.json");
    assert_eq!(doc["openapi"], "3.1.0");
    let paths = doc["paths"].as_object().unwrap();
    let mut documented = BTreeSet::new();
    for (p, ops) in paths {
        for m in ops.as_object().unwrap().keys() {
            documented.insert((m.to_ascii_uppercase(), p.clone()));
        }
    }
    let routed: BTreeSet<(String, String)> = ROUTES
        .iter()
        .map(|(m, p)| (m.to_string(), p.to_string()))
        .collect();
    let missing: Vec<_> = routed.difference(&documented).collect();
    let extra: Vec<_> = documented.difference(&routed).collect();
    assert!(
        missing.is_empty(),
        "routes missing from openapi.json: {missing:?}"
    );
    assert!(
        extra.is_empty(),
        "openapi.json documents unknown routes: {extra:?}"
    );
    // Every operation names its responses and every non public one its role.
    for ((m, p), ops) in documented.iter().map(|k| (k, &paths[&k.1])) {
        let op = &ops[m.to_ascii_lowercase()];
        assert!(op["responses"].is_object(), "{m} {p}");
        let public = matches!(p.as_str(), "/v1/health" | "/metrics" | "/review");
        assert_eq!(op["x-valkyr-role"].is_string(), !public, "{m} {p} role");
    }
    let webhooks = doc["webhooks"].as_object().unwrap();
    let names: BTreeSet<&str> = webhooks.keys().map(String::as_str).collect();
    let expected: BTreeSet<&str> = valkyr_server::webhook::EVENT_TYPES
        .iter()
        .copied()
        .collect();
    assert_eq!(names, expected);
}

/// Parses `example` as `T`, re-serializes it and checks the fields against
/// the schema's `properties` and `required`.
fn check<T: DeserializeOwned + Serialize>(name: &str, schema: &Value, example: &Value) {
    let parsed: T = serde_json::from_value(example.clone())
        .unwrap_or_else(|e| panic!("example of {name} does not parse: {e}\n{example}"));
    let back = serde_json::to_value(&parsed).unwrap();
    if let (Some(props), Some(obj)) = (schema["properties"].as_object(), back.as_object()) {
        for k in obj.keys() {
            assert!(
                props.contains_key(k),
                "{name}: field '{k}' is not documented"
            );
        }
        for r in schema["required"].as_array().into_iter().flatten() {
            let r = r.as_str().unwrap();
            assert!(
                obj.contains_key(r),
                "{name}: required '{r}' is not serialized"
            );
        }
        for k in props.keys() {
            assert!(
                obj.contains_key(k)
                    || !schema["required"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|r| r == k),
                "{name}: documented required field '{k}' missing"
            );
        }
    }
}

#[test]
fn component_examples_parse_as_rust_types() {
    let doc = load("openapi.json");
    let schemas = doc["components"]["schemas"].as_object().unwrap();
    let mut checked = 0;
    for (name, schema) in schemas {
        for ex in schema["examples"].as_array().into_iter().flatten() {
            checked += 1;
            match name.as_str() {
                "Vec3" => check::<Vec3>(name, schema, ex),
                "World" => check::<World>(name, schema, ex),
                "Event" | "Frame" | "Shot" | "AbilityUse" | "EconomyChange" | "ItemEvent"
                | "SoundEvent" | "Spawn" | "Profile" | "Decoy" | "MatchEnd" | "ClientReport"
                | "StateReport" => {
                    let e: Event = serde_json::from_value(ex.clone())
                        .unwrap_or_else(|e| panic!("{name}: {e}"));
                    check::<Event>(name, schema, &serde_json::to_value(e).unwrap());
                }
                "Evidence" => check::<Evidence>(name, schema, ex),
                "Flag" => check::<Flag>(name, schema, ex),
                "Verdict" => check::<Verdict>(name, schema, ex),
                "TrustReport" => check::<TrustReport>(name, schema, ex),
                "Policy" => check::<Policy>(name, schema, ex),
                "EvidenceBundle" => check::<EvidenceBundle>(name, schema, ex),
                "MatchReport" => check::<MatchReport>(name, schema, ex),
                "EventBatch" => check::<EventBatch>(name, schema, ex),
                "EventsResponse" => check::<EventsResponse>(name, schema, ex),
                "EndResponse" => check::<EndResponse>(name, schema, ex),
                "ActionItem" => check::<ActionItem>(name, schema, ex),
                "ActionsResponse" => check::<ActionsResponse>(name, schema, ex),
                "VerdictsResponse" => check::<VerdictsResponse>(name, schema, ex),
                "Hello" => check::<Hello>(name, schema, ex),
                "Challenge" => check::<Challenge>(name, schema, ex),
                "Signals" => check::<Signals>(name, schema, ex),
                "Heartbeat" => check::<Heartbeat>(name, schema, ex),
                "HeartbeatReport" => check::<HeartbeatReport>(name, schema, ex),
                "SessionRequest" => check::<SessionRequest>(name, schema, ex),
                "SessionResponse" => check::<SessionResponse>(name, schema, ex),
                "HeartbeatRequest" => check::<HeartbeatRequest>(name, schema, ex),
                "HeartbeatResponse" => check::<HeartbeatResponse>(name, schema, ex),
                "JurorRequest" => check::<JurorRequest>(name, schema, ex),
                "CaseRequest" => check::<CaseRequest>(name, schema, ex),
                "CaseCreated" => check::<CaseCreated>(name, schema, ex),
                "CaseSummary" => check::<CaseSummary>(name, schema, ex),
                "CaseList" => check::<CaseList>(name, schema, ex),
                "CaseOutcome" => check::<CaseOutcome>(name, schema, ex),
                "CaseView" => check::<CaseView>(name, schema, ex),
                "CaseDetail" => check::<CaseDetail>(name, schema, ex),
                "VoteRequest" => check::<VoteRequest>(name, schema, ex),
                "CollusionResponse" => check::<CollusionResponse>(name, schema, ex),
                "Health" => check::<Health>(name, schema, ex),
                "AuditEntry" => check::<AuditEntry>(name, schema, ex),
                "AuditResponse" => check::<AuditResponse>(name, schema, ex),
                "Error" => check::<ErrorBody>(name, schema, ex),
                "VerdictData" => check::<VerdictData>(name, schema, ex),
                "ReviewClosedData" => check::<ReviewClosedData>(name, schema, ex),
                "GuardSignalRecord" => check::<GuardSignalRecord>(name, schema, ex),
                "Ban" => check::<Ban>(name, schema, ex),
                "BanRequest" => check::<BanRequest>(name, schema, ex),
                "BanList" => check::<BanList>(name, schema, ex),
                "Appeal" => check::<Appeal>(name, schema, ex),
                "AppealRequest" => check::<AppealRequest>(name, schema, ex),
                "DecisionRequest" => check::<DecisionRequest>(name, schema, ex),
                "AppealList" => check::<AppealList>(name, schema, ex),
                "WarningRequest" => check::<WarningRequest>(name, schema, ex),
                "Warning" => check::<Warning>(name, schema, ex),
                "KickRequest" => check::<KickRequest>(name, schema, ex),
                "Kick" => check::<Kick>(name, schema, ex),
                "Wave" => check::<Wave>(name, schema, ex),
                "WavesResponse" => check::<WavesResponse>(name, schema, ex),
                "LinkRequest" => check::<LinkRequest>(name, schema, ex),
                "PlayerLinks" => check::<PlayerLinks>(name, schema, ex),
                "Standing" => check::<Standing>(name, schema, ex),
                "GuardPayload" => check::<GuardPayload>(name, schema, ex),
                "GuardEnvelope" => {
                    check::<GuardEnvelope>(name, schema, ex);
                    // The signed payload text is a valid payload too.
                    let inner: GuardPayload =
                        serde_json::from_str(ex["payload"].as_str().unwrap()).unwrap();
                    assert_eq!(inner.version, 1);
                }
                "GuardResponse" => check::<GuardResponse>(name, schema, ex),
                "GuardSignalData" => check::<GuardSignalData>(name, schema, ex),
                other => panic!("no Rust type mapped for the example of {other}"),
            }
        }
    }
    assert!(checked >= 50, "only {checked} examples");
    // Unused import guard: CollusionPair is part of CollusionResponse.
    let _ = std::any::type_name::<CollusionPair>();
}

#[test]
fn schema_and_webhook_examples_parse() {
    let doc = load("openapi.json");
    let files: Vec<(String, &str)> = valkyr_server::webhook::EVENT_TYPES
        .iter()
        .map(|k| (format!("webhook-{}.schema.json", k.replace('.', "-")), *k))
        .collect();
    for (file, kind) in &files {
        let (file, kind) = (file.as_str(), *kind);
        let s = load(&format!("schemas/{file}"));
        assert_eq!(s["$schema"], "https://json-schema.org/draft/2020-12/schema");
        let examples = s["examples"].as_array().unwrap();
        assert!(!examples.is_empty());
        let mut all: Vec<Value> = examples.clone();
        all.push(
            doc["webhooks"][kind]["post"]["requestBody"]["content"]["application/json"]["example"]
                .clone(),
        );
        for ex in &all {
            assert_eq!(ex["type"], kind);
            match kind {
                "verdict" => check::<WebhookEnvelope<VerdictData>>(file, &s, ex),
                "action" => check::<WebhookEnvelope<ActionItem>>(file, &s, ex),
                "review.closed" => check::<WebhookEnvelope<ReviewClosedData>>(file, &s, ex),
                "kick" => check::<WebhookEnvelope<Kick>>(file, &s, ex),
                "warning" => check::<WebhookEnvelope<Warning>>(file, &s, ex),
                "wave.executed" => check::<WebhookEnvelope<Wave>>(file, &s, ex),
                "appeal.filed" | "appeal.decided" => check::<WebhookEnvelope<Appeal>>(file, &s, ex),
                "guard.signal" => check::<WebhookEnvelope<GuardSignalData>>(file, &s, ex),
                k if k.starts_with("ban.") => check::<WebhookEnvelope<Ban>>(file, &s, ex),
                other => panic!("no Rust type for webhook {other}"),
            }
        }
        // Every $ref resolves inside the file.
        let text = s.to_string();
        for part in text.split("\"$ref\":\"#/$defs/").skip(1) {
            let name = &part[..part.find('"').unwrap()];
            assert!(s["$defs"][name].is_object(), "{file}: dangling $ref {name}");
        }
    }
    let g = load("schemas/guard-signal.schema.json");
    for ex in g["examples"].as_array().unwrap() {
        check::<GuardEnvelope>("guard-signal", &g, ex);
    }
    let t = load("schemas/telemetry-batch.schema.json");
    for ex in t["examples"].as_array().unwrap() {
        check::<EventBatch>("telemetry-batch", &t, ex);
    }
}

#[test]
fn real_webhook_bodies_match_the_schemas() {
    // A body as produced by the dispatcher round trips through the types.
    let v = valkyr_server::webhook::envelope(
        "action",
        "evt_0123456789abcdef0123456789abcdef",
        5,
        serde_json::to_value(ActionItem {
            id: 1,
            player: 2,
            action: valkyr_core::Action::Kick,
            reason: "r".into(),
            match_id: None,
            at_ms: 5,
        })
        .unwrap(),
    );
    let s = load("schemas/webhook-action.schema.json");
    check::<WebhookEnvelope<ActionItem>>("action", &s, &v);
}
