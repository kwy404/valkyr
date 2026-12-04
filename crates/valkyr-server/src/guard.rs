//! Signed tier signals from valkyr-guard agents.
//!
//! The agent (or the game server relaying it) posts a [`GuardEnvelope`] to
//! `POST /v1/guard/signals`. The envelope carries the signed payload as JSON
//! text, so relays can re-encode the outer JSON without breaking the
//! signature:
//!
//! ```text
//! {"key_id": "studio-2026",
//!  "payload": "{\"version\":1,\"session_id\":\"...\",\"seq\":4,\"sent_ms\":...,\"signals\":[...]}",
//!  "signature": "<128 hex: Ed25519 over \"valkyr-guard-signal-v1\" || 0x00 || payload bytes>"}
//! ```
//!
//! Verification uses Ed25519 strict verification against keys pinned in
//! `[[guard.keys]]`, the same scheme valkyr-guard uses for its sensor
//! batches. The server then checks the clock skew of `sent_ms`, rejects a
//! `seq` that does not increase per key and session, resolves the player,
//! and turns every known signal type into a `client.guard.<type>` flag in
//! the [`valkyr_core::Category::Client`] family. Signals are hints: a
//! verdict built only from client evidence is capped at `review` unless the
//! signal type is configured as strong.
//!
//! | Signal type | Rule | Default severity | Default weight (LLR) | valkyr-guard source |
//! |---|---|---|---|---|
//! | `integrity_violation` | `client.guard.integrity_violation` | 0.5 | 0.8 | valkyr-client manifest or code drift |
//! | `injected_code` | `client.guard.injected_code` | 0.6 | 1.0 | sensor `remote_thread` |
//! | `memory_editor` | `client.guard.memory_editor` | 0.5 | 0.8 | sensor `handle_stripped`, `vm_read`, `vm_write`, `task_port` |
//! | `debugger` | `client.guard.debugger` | 0.4 | 0.6 | sensor `ptrace_attach`, client debugger signal |
//! | `heartbeat_loss` | `client.guard.heartbeat_loss` | 0.3 | 0.4 | gate `client.kernel.sensor_lost`, missed heartbeats |
//! | `vulnerable_driver` | `client.guard.vulnerable_driver` | 0.4 | 0.6 | sensor `driver_load` (known bad) |
//! | `unsigned_driver` | `client.guard.unsigned_driver` | 0.3 | 0.4 | sensor `driver_load` (unsigned) |
//! | `event_flood` | `client.guard.event_flood` | 0.2 | 0.3 | batch `dropped` counter |

use crate::types::{GuardEnvelope, GuardPayload, GuardSignalRecord};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use std::collections::BTreeMap;
use valkyr_core::{Category, Evidence, Flag, PlayerId};

/// Domain separation prefix of the signed message.
pub const SIGNING_CONTEXT: &[u8] = b"valkyr-guard-signal-v1\0";

/// Payload format version.
pub const PAYLOAD_VERSION: u32 = 1;

/// Longest kept `detail`.
pub const MAX_DETAIL: usize = 200;

/// `(type, rule, default severity, default LLR, description)`.
pub const SIGNAL_TYPES: [(&str, &str, f64, f64, &str); 8] = [
    (
        "integrity_violation",
        "client.guard.integrity_violation",
        0.5,
        0.8,
        "game files or code differ from the signed manifest",
    ),
    (
        "injected_code",
        "client.guard.injected_code",
        0.6,
        1.0,
        "code was started inside the game by another process",
    ),
    (
        "memory_editor",
        "client.guard.memory_editor",
        0.5,
        0.8,
        "another process opened or accessed game memory",
    ),
    (
        "debugger",
        "client.guard.debugger",
        0.4,
        0.6,
        "a debugger attached to the game",
    ),
    (
        "heartbeat_loss",
        "client.guard.heartbeat_loss",
        0.3,
        0.4,
        "the protection layer stopped answering",
    ),
    (
        "vulnerable_driver",
        "client.guard.vulnerable_driver",
        0.4,
        0.6,
        "a known vulnerable kernel driver loaded",
    ),
    (
        "unsigned_driver",
        "client.guard.unsigned_driver",
        0.3,
        0.4,
        "an unsigned kernel driver loaded",
    ),
    (
        "event_flood",
        "client.guard.event_flood",
        0.2,
        0.3,
        "sensor events were dropped because of a flood",
    ),
];

/// Looks up a signal type: `(rule, severity, llr, description)`.
pub fn signal_type(kind: &str) -> Option<(&'static str, f64, f64, &'static str)> {
    SIGNAL_TYPES
        .iter()
        .find(|t| t.0 == kind)
        .map(|t| (t.1, t.2, t.3, t.4))
}

/// Adds the default weights of the guard rules (and `account.ban_evasion`)
/// to a trust configuration, keeping values the operator set.
pub fn with_default_llr(
    mut cfg: valkyr_core::trust::TrustConfig,
) -> valkyr_core::trust::TrustConfig {
    for t in SIGNAL_TYPES {
        cfg.rule_llr.entry(t.1.to_string()).or_insert(t.3);
    }
    cfg.rule_llr
        .entry("account.ban_evasion".to_string())
        .or_insert(1.0);
    cfg
}

/// Why an envelope was rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuardError {
    /// `key_id` is not pinned.
    UnknownKey,
    /// The signature is malformed or does not verify.
    BadSignature,
    /// The payload is not valid JSON for [`GuardPayload`] or has a wrong
    /// version.
    BadPayload(String),
}

impl std::fmt::Display for GuardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GuardError::UnknownKey => f.write_str("key_id is not pinned in [[guard.keys]]"),
            GuardError::BadSignature => f.write_str("signature does not verify"),
            GuardError::BadPayload(m) => write!(f, "invalid payload: {m}"),
        }
    }
}

/// The signed message for a payload text.
pub fn signing_message(payload: &str) -> Vec<u8> {
    let mut m = Vec::with_capacity(SIGNING_CONTEXT.len() + payload.len());
    m.extend_from_slice(SIGNING_CONTEXT);
    m.extend_from_slice(payload.as_bytes());
    m
}

/// Signs a payload (agents, tests and tooling).
pub fn sign(key: &SigningKey, key_id: &str, payload: &GuardPayload) -> GuardEnvelope {
    let text = serde_json::to_string(payload).unwrap_or_default();
    let sig = key.sign(&signing_message(&text));
    GuardEnvelope {
        key_id: key_id.to_string(),
        payload: text,
        signature: crate::hex::encode(&sig.to_bytes()),
    }
}

/// Verifies an envelope against the pinned keys and parses the payload.
///
/// # Errors
/// See [`GuardError`].
pub fn verify(
    keys: &[(String, VerifyingKey)],
    env: &GuardEnvelope,
) -> Result<GuardPayload, GuardError> {
    let key = keys
        .iter()
        .find(|(id, _)| *id == env.key_id)
        .map(|(_, k)| k)
        .ok_or(GuardError::UnknownKey)?;
    let raw = crate::hex::decode(env.signature.trim()).ok_or(GuardError::BadSignature)?;
    let bytes: [u8; 64] = raw.try_into().map_err(|_| GuardError::BadSignature)?;
    let sig = Signature::from_bytes(&bytes);
    key.verify_strict(&signing_message(&env.payload), &sig)
        .map_err(|_| GuardError::BadSignature)?;
    let p: GuardPayload =
        serde_json::from_str(&env.payload).map_err(|e| GuardError::BadPayload(e.to_string()))?;
    if p.version != PAYLOAD_VERSION {
        return Err(GuardError::BadPayload(format!(
            "version {} is not supported (expected {PAYLOAD_VERSION})",
            p.version
        )));
    }
    Ok(p)
}

fn clip(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(MAX_DETAIL)
        .collect()
}

/// Turns the known signals of a verified payload into flags and records.
/// Returns `(flags, records, ignored types)`.
pub fn to_flags(
    payload: &GuardPayload,
    key_id: &str,
    player: PlayerId,
    now: u64,
    weights: &BTreeMap<String, f64>,
) -> (Vec<Flag>, Vec<GuardSignalRecord>, Vec<String>) {
    let (mut flags, mut records, mut ignored) = (Vec::new(), Vec::new(), Vec::new());
    for s in &payload.signals {
        let Some((rule, severity, _, what)) = signal_type(&s.kind) else {
            ignored.push(clip(&s.kind));
            continue;
        };
        if s.count == 0 {
            continue;
        }
        let severity = weights.get(&s.kind).copied().unwrap_or(severity);
        let detail = s.detail.as_deref().map(clip).filter(|d| !d.is_empty());
        let summary = match &detail {
            Some(d) => format!("guard: {} x{} ({d})", what, s.count),
            None => format!("guard: {} x{}", what, s.count),
        };
        flags.push(Flag::new(
            rule,
            Category::Client,
            player,
            now,
            severity,
            summary,
            vec![Evidence::info("count", f64::from(s.count), "events")],
        ));
        records.push(GuardSignalRecord {
            at_ms: now,
            key_id: key_id.to_string(),
            kind: s.kind.clone(),
            rule: rule.to_string(),
            count: s.count,
            detail,
        });
    }
    (flags, records, ignored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::GuardSignal;

    fn payload() -> GuardPayload {
        GuardPayload {
            version: 1,
            game: Some("arena".into()),
            session_id: Some("s1".into()),
            player: Some(7),
            seq: 1,
            sent_ms: 1000,
            signals: vec![
                GuardSignal {
                    kind: "injected_code".into(),
                    count: 2,
                    detail: Some("remote thread\nx".into()),
                    observed_ms: None,
                },
                GuardSignal {
                    kind: "future_thing".into(),
                    count: 1,
                    detail: None,
                    observed_ms: None,
                },
            ],
        }
    }

    #[test]
    fn sign_verify_and_map() {
        let sk = SigningKey::from_bytes(&[9; 32]);
        let keys = vec![("k1".to_string(), sk.verifying_key())];
        let env = sign(&sk, "k1", &payload());
        let p = verify(&keys, &env).unwrap();
        assert_eq!(p, payload());
        let (flags, recs, ignored) = to_flags(&p, "k1", 7, 5, &BTreeMap::new());
        assert_eq!(flags.len(), 1);
        assert_eq!(flags[0].rule, "client.guard.injected_code");
        assert_eq!(flags[0].category, Category::Client);
        assert!((flags[0].severity - 0.6).abs() < 1e-12);
        assert_eq!(recs[0].detail.as_deref(), Some("remote threadx"));
        assert_eq!(ignored, vec!["future_thing".to_string()]);
        let w: BTreeMap<String, f64> = [("injected_code".to_string(), 0.9)].into();
        assert!((to_flags(&p, "k1", 7, 5, &w).0[0].severity - 0.9).abs() < 1e-12);

        let mut bad = env.clone();
        bad.payload = bad.payload.replace("\"seq\":1", "\"seq\":2");
        assert_eq!(verify(&keys, &bad), Err(GuardError::BadSignature));
        let mut bad = env.clone();
        bad.key_id = "k2".into();
        assert_eq!(verify(&keys, &bad), Err(GuardError::UnknownKey));
        let mut bad = env.clone();
        bad.signature = "zz".into();
        assert_eq!(verify(&keys, &bad), Err(GuardError::BadSignature));
        let other = SigningKey::from_bytes(&[8; 32]);
        assert_eq!(
            verify(&keys, &sign(&other, "k1", &payload())),
            Err(GuardError::BadSignature)
        );
        let mut v2 = payload();
        v2.version = 2;
        assert!(matches!(
            verify(&keys, &sign(&sk, "k1", &v2)),
            Err(GuardError::BadPayload(_))
        ));
    }

    #[test]
    fn default_weights() {
        let t = with_default_llr(valkyr_core::trust::TrustConfig::default());
        assert_eq!(t.rule_llr["client.guard.injected_code"], 1.0);
        assert_eq!(t.rule_llr["account.ban_evasion"], 1.0);
        for (k, rule, sev, llr, _) in SIGNAL_TYPES {
            assert!(rule.ends_with(k));
            assert!(sev > 0.0 && sev <= 0.6 && llr <= 1.0);
        }
    }
}
