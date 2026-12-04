//! Webhook delivery.
//!
//! Events are rendered once per receiver, queued, and sent by one
//! background thread with the minimal client in [`crate::http_client`].
//! Network errors, `5xx` and `429` answers are retried with exponential
//! backoff (`retry_base_ms`, then twice that, and so on) up to
//! `max_attempts`; other `4xx` answers are final. The `id` of an event and
//! the `Valkyr-Delivery` header stay the same across retries so receivers
//! can deduplicate; the signature timestamp is fresh on every attempt.
//!
//! Headers of every request:
//!
//! | Header | Value |
//! |---|---|
//! | `Content-Type` | `application/json` |
//! | `Valkyr-Event` | the event type, one of [`EVENT_TYPES`] |
//! | `Valkyr-Delivery` | delivery id, `dlv_` + 32 hex digits |
//! | `Valkyr-Signature` | `t=<unix ms>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>` |
//!
//! Only `http://` URLs are delivered. For `https://` receivers, run a local
//! relay or reverse proxy (for example a TLS terminating proxy on the same
//! host) and point the webhook at its `http://` address.

use crate::config::{WebhookConfig, WebhookFormat};
use crate::metrics::Metrics;
use crate::types::WebhookEnvelope;
use serde_json::{json, Value};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use valkyr_core::Action;

/// `verdict` event type.
pub const EVENT_VERDICT: &str = "verdict";
/// `action` event type.
pub const EVENT_ACTION: &str = "action";
/// `review.closed` event type.
pub const EVENT_REVIEW_CLOSED: &str = "review.closed";
/// `kick` event type (data: `Kick`).
pub const EVENT_KICK: &str = "kick";
/// `warning` event type (data: `Warning`).
pub const EVENT_WARNING: &str = "warning";
/// `ban.created` event type (data: `Ban`, status `active` or `queued`).
pub const EVENT_BAN_CREATED: &str = "ban.created";
/// `ban.activated` event type: a queued ban took effect in a wave.
pub const EVENT_BAN_ACTIVATED: &str = "ban.activated";
/// `ban.updated` event type: a ban was reduced on appeal.
pub const EVENT_BAN_UPDATED: &str = "ban.updated";
/// `ban.revoked` event type: unban or overturned appeal.
pub const EVENT_BAN_REVOKED: &str = "ban.revoked";
/// `ban.expired` event type: a temporary ban ran out.
pub const EVENT_BAN_EXPIRED: &str = "ban.expired";
/// `wave.executed` event type (data: `Wave`).
pub const EVENT_WAVE_EXECUTED: &str = "wave.executed";
/// `appeal.filed` event type (data: `Appeal`).
pub const EVENT_APPEAL_FILED: &str = "appeal.filed";
/// `appeal.decided` event type (data: `Appeal`).
pub const EVENT_APPEAL_DECIDED: &str = "appeal.decided";
/// `guard.signal` event type (data: `GuardSignalData`).
pub const EVENT_GUARD_SIGNAL: &str = "guard.signal";
/// Every event type.
pub const EVENT_TYPES: [&str; 14] = [
    EVENT_VERDICT,
    EVENT_ACTION,
    EVENT_REVIEW_CLOSED,
    EVENT_KICK,
    EVENT_WARNING,
    EVENT_BAN_CREATED,
    EVENT_BAN_ACTIVATED,
    EVENT_BAN_UPDATED,
    EVENT_BAN_REVOKED,
    EVENT_BAN_EXPIRED,
    EVENT_WAVE_EXECUTED,
    EVENT_APPEAL_FILED,
    EVENT_APPEAL_DECIDED,
    EVENT_GUARD_SIGNAL,
];

/// A fresh event id, `evt_` followed by 32 hex digits.
pub fn event_id() -> String {
    random_id("evt_")
}

/// Deliveries waiting (including retries) before new ones are dropped.
pub const MAX_PENDING: usize = 10_000;

/// Delay before attempt `attempt` (1 based) is retried.
pub fn backoff(base_ms: u64, attempt: u32) -> Duration {
    let shift = attempt.saturating_sub(1).min(20);
    Duration::from_millis(base_ms.saturating_mul(1u64 << shift).min(3_600_000))
}

/// Builds the valkyr envelope for an event.
pub fn envelope(kind: &str, id: &str, created_ms: u64, data: Value) -> Value {
    serde_json::to_value(WebhookEnvelope {
        id: id.to_string(),
        kind: kind.to_string(),
        created_ms,
        data,
    })
    .unwrap_or(Value::Null)
}

fn action_color(a: &str) -> u32 {
    match a {
        "ban" => 0x9b1c31,
        "restrict" => 0xd9480f,
        "kick" => 0xe8590c,
        "shadow_queue" => 0xf59f00,
        "review" => 0x4c6ef5,
        _ => 0x868e96,
    }
}

fn s(v: &Value) -> String {
    match v {
        Value::String(x) => x.clone(),
        Value::Null => "none".into(),
        other => other.to_string(),
    }
}

fn clip(t: &str, n: usize) -> String {
    if t.chars().count() <= n {
        t.to_string()
    } else {
        let mut c: String = t.chars().take(n.saturating_sub(3)).collect();
        c.push_str("...");
        c
    }
}

/// Renders a Discord compatible body (`{"content","embeds"}`) for an event.
pub fn discord_body(kind: &str, data: &Value) -> Value {
    let field = |name: &str, value: String| json!({"name": name, "value": clip(&value, 1024), "inline": true});
    match kind {
        EVENT_VERDICT => {
            let v = &data["verdict"];
            let action = s(&v["action"]);
            let rules: Vec<String> = v["flags"]
                .as_array()
                .map(|fs| {
                    fs.iter()
                        .take(10)
                        .map(|f| format!("`{}` {}", s(&f["rule"]), s(&f["summary"])))
                        .collect()
                })
                .unwrap_or_default();
            json!({
                "content": clip(&format!("valkyr verdict for player {}: {}", s(&v["player"]), action), 2000),
                "embeds": [{
                    "title": clip(&format!("Verdict: {action}"), 256),
                    "description": clip(&if rules.is_empty() { s(&v["reason"]) } else { rules.join("\n") }, 4096),
                    "color": action_color(&action),
                    "fields": [
                        field("Player", s(&v["player"])),
                        field("Trust", format!("{:.1}", v["trust"].as_f64().unwrap_or(0.0))),
                        field("Probability", format!("{:.3}", v["probability"].as_f64().unwrap_or(0.0))),
                        field("Match", s(&data["match_id"])),
                    ],
                    "footer": {"text": "valkyr"}
                }]
            })
        }
        EVENT_ACTION => {
            let action = s(&data["action"]);
            json!({
                "content": clip(&format!("valkyr action: {} player {}", action, s(&data["player"])), 2000),
                "embeds": [{
                    "title": clip(&format!("Action: {action}"), 256),
                    "description": clip(&s(&data["reason"]), 4096),
                    "color": action_color(&action),
                    "fields": [
                        field("Player", s(&data["player"])),
                        field("Match", s(&data["match_id"])),
                        field("Action id", s(&data["id"])),
                    ],
                    "footer": {"text": "valkyr"}
                }]
            })
        }
        EVENT_REVIEW_CLOSED => {
            let o = &data["outcome"];
            json!({
                "content": clip(&format!("valkyr review case {} closed: {}", s(&data["case_id"]), s(&o["decision"])), 2000),
                "embeds": [{
                    "title": clip(&format!("Review case {} closed", s(&data["case_id"])), 256),
                    "description": clip(&format!("Decision: {}", s(&o["decision"])), 4096),
                    "color": 0x4c6ef5,
                    "fields": [
                        field("Suspect", s(&data["suspect"])),
                        field("Votes", s(&o["votes"])),
                        field("Cheating weight", format!("{:.2}", o["cheating_weight"].as_f64().unwrap_or(0.0))),
                        field("Clean weight", format!("{:.2}", o["clean_weight"].as_f64().unwrap_or(0.0))),
                    ],
                    "footer": {"text": "valkyr"}
                }]
            })
        }
        _ => {
            let player = if data["player"].is_null() {
                s(&data["ban"]["player"])
            } else {
                s(&data["player"])
            };
            let what = data["kind"]
                .as_str()
                .or(data["status"].as_str())
                .unwrap_or("");
            let text = ["reason", "statement", "note"]
                .iter()
                .find_map(|k| data[*k].as_str())
                .unwrap_or("");
            let color = match kind {
                EVENT_BAN_CREATED | EVENT_BAN_ACTIVATED => action_color("ban"),
                EVENT_KICK => action_color("kick"),
                EVENT_WARNING | EVENT_GUARD_SIGNAL => action_color("shadow_queue"),
                _ => action_color("review"),
            };
            json!({
                "content": clip(&format!("valkyr {kind}: player {player} {what}"), 2000),
                "embeds": [{
                    "title": clip(&format!("{kind} {what}"), 256),
                    "description": clip(text, 4096),
                    "color": color,
                    "fields": [
                        field("Player", player),
                        field("Id", s(&data["id"])),
                        field("Scope", s(&data["scope"])),
                    ],
                    "footer": {"text": "valkyr"}
                }]
            })
        }
    }
}

#[derive(Debug)]
struct Job {
    hook: usize,
    kind: &'static str,
    delivery: String,
    body: Vec<u8>,
    attempt: u32,
    due: Instant,
}

/// Queues and delivers webhooks on a background thread.
#[derive(Debug)]
pub struct Dispatcher {
    hooks: Arc<Vec<WebhookConfig>>,
    tx: Mutex<Option<Sender<Job>>>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

fn random_id(prefix: &str) -> String {
    format!(
        "{prefix}{}",
        crate::hex::random_hex(16).unwrap_or_else(|_| format!("{:032x}", crate::now_ms()))
    )
}

impl Dispatcher {
    /// Starts the delivery thread (no thread without webhooks).
    pub fn start(hooks: Vec<WebhookConfig>, metrics: Arc<Metrics>) -> Dispatcher {
        let hooks = Arc::new(hooks);
        if hooks.is_empty() {
            return Dispatcher {
                hooks,
                tx: Mutex::new(None),
                handle: Mutex::new(None),
            };
        }
        let (tx, rx) = channel::<Job>();
        let h2 = hooks.clone();
        let handle = std::thread::Builder::new()
            .name("valkyr-webhooks".into())
            .spawn(move || {
                let mut pending: Vec<Job> = Vec::new();
                let mut open = true;
                while open || !pending.is_empty() {
                    let now = Instant::now();
                    let wait = pending
                        .iter()
                        .map(|j| j.due.saturating_duration_since(now))
                        .min()
                        .unwrap_or(Duration::from_millis(500));
                    if open {
                        match rx.recv_timeout(wait) {
                            Ok(j) => {
                                if pending.len() >= MAX_PENDING {
                                    metrics.add_webhook_dropped();
                                } else {
                                    pending.push(j);
                                }
                                continue;
                            }
                            Err(RecvTimeoutError::Timeout) => {}
                            Err(RecvTimeoutError::Disconnected) => {
                                // Shutting down: one last attempt for everything.
                                open = false;
                                for j in pending.iter_mut() {
                                    j.due = Instant::now();
                                    j.attempt = j.attempt.max(h2[j.hook].max_attempts);
                                }
                            }
                        }
                    }
                    let now = Instant::now();
                    let (due, rest): (Vec<Job>, Vec<Job>) =
                        pending.drain(..).partition(|j| j.due <= now);
                    pending = rest;
                    for mut job in due {
                        let hook = &h2[job.hook];
                        match deliver(hook, &job) {
                            Ok(()) => metrics.add_webhook(true),
                            Err(retry) => {
                                if retry && job.attempt < hook.max_attempts {
                                    job.due =
                                        Instant::now() + backoff(hook.retry_base_ms, job.attempt);
                                    job.attempt += 1;
                                    pending.push(job);
                                } else {
                                    metrics.add_webhook(false);
                                }
                            }
                        }
                    }
                }
            })
            .ok();
        Dispatcher {
            hooks,
            tx: Mutex::new(Some(tx)),
            handle: Mutex::new(handle),
        }
    }

    /// True when at least one webhook is configured.
    pub fn enabled(&self) -> bool {
        !self.hooks.is_empty()
    }

    /// Queues an event for every webhook subscribed to `kind` whose
    /// `min_action` is reached by `action` (`None` skips the check).
    /// Returns the event id.
    pub fn emit(&self, kind: &'static str, data: Value, action: Option<Action>) -> String {
        let id = event_id();
        let env = envelope(kind, &id, crate::now_ms(), data.clone());
        self.emit_envelope(kind, &env, &data, action);
        id
    }

    /// Queues an already built envelope (same filters as
    /// [`Dispatcher::emit`]).
    pub fn emit_envelope(
        &self,
        kind: &'static str,
        env: &Value,
        data: &Value,
        action: Option<Action>,
    ) {
        let tx = self.tx.lock().unwrap_or_else(|p| p.into_inner());
        let Some(tx) = tx.as_ref() else {
            return;
        };
        for (i, h) in self.hooks.iter().enumerate() {
            if !h.events.iter().any(|e| e == kind) {
                continue;
            }
            if let Some(a) = action {
                if a < h.min_action {
                    continue;
                }
            }
            let body = match h.format {
                WebhookFormat::Json => serde_json::to_vec(env),
                WebhookFormat::Discord => serde_json::to_vec(&discord_body(kind, data)),
            }
            .unwrap_or_default();
            let _ = tx.send(Job {
                hook: i,
                kind,
                delivery: random_id("dlv_"),
                body,
                attempt: 1,
                due: Instant::now(),
            });
        }
    }

    /// Stops accepting events, makes a last delivery attempt for queued
    /// ones and joins the thread.
    pub fn shutdown(&self) {
        self.tx.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(h) = self.handle.lock().unwrap_or_else(|p| p.into_inner()).take() {
            let _ = h.join();
        }
    }
}

/// Sends one attempt. `Err(true)` means retry, `Err(false)` means give up.
fn deliver(hook: &WebhookConfig, job: &Job) -> Result<(), bool> {
    let t = crate::now_ms();
    let sig = crate::signature::sign_header(hook.secret.as_bytes(), t, &job.body);
    let headers = [
        ("Content-Type", "application/json"),
        ("Valkyr-Event", job.kind),
        ("Valkyr-Delivery", job.delivery.as_str()),
        ("Valkyr-Signature", sig.as_str()),
    ];
    match crate::http_client::request(
        "POST",
        &hook.url,
        &headers,
        &job.body,
        Duration::from_millis(hook.timeout_ms),
    ) {
        Ok(r) if (200..300).contains(&r.status) => Ok(()),
        Ok(r) if r.status >= 500 || r.status == 429 || r.status == 408 => Err(true),
        Ok(_) => Err(false),
        Err(crate::http_client::HttpError::BadUrl(_)) => Err(false),
        Err(_) => Err(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles() {
        assert_eq!(backoff(1000, 1), Duration::from_secs(1));
        assert_eq!(backoff(1000, 2), Duration::from_secs(2));
        assert_eq!(backoff(1000, 3), Duration::from_secs(4));
        assert_eq!(backoff(1000, 60), Duration::from_secs(3600));
    }

    #[test]
    fn discord_format() {
        let verdict = json!({
            "match_id": "m1",
            "verdict": {
                "player": 7, "server_time_ms": 1, "probability": 0.98, "trust": 2.0,
                "action": "kick", "reason": "kick: probability 0.980 from 2 rule(s)",
                "flags": [{"rule": "movement.speed", "category": "movement", "player": 7,
                           "server_time_ms": 1, "severity": 1.0, "summary": "too fast",
                           "evidence": []}]
            }
        });
        let b = discord_body(EVENT_VERDICT, &verdict);
        assert!(b["content"].as_str().unwrap().contains("player 7: kick"));
        let e = &b["embeds"][0];
        assert_eq!(e["title"], "Verdict: kick");
        assert!(e["description"]
            .as_str()
            .unwrap()
            .contains("`movement.speed` too fast"));
        assert_eq!(e["color"], 0xe8590c);
        assert_eq!(e["fields"][0]["value"], "7");
        assert_eq!(e["fields"][3]["value"], "m1");

        let action = json!({"id": 3, "player": 9, "action": "ban", "reason": "r", "match_id": null, "at_ms": 5});
        let b = discord_body(EVENT_ACTION, &action);
        assert_eq!(b["embeds"][0]["title"], "Action: ban");
        assert_eq!(b["embeds"][0]["fields"][1]["value"], "none");

        let closed = json!({"case_id": 4, "suspect": 7, "outcome": {"decision": "Guilty", "cheating_weight": 2.5,
            "clean_weight": 0.5, "unsure": 0, "votes": 5, "closed_ms": 9}});
        let b = discord_body(EVENT_REVIEW_CLOSED, &closed);
        assert!(b["content"].as_str().unwrap().ends_with("closed: Guilty"));
        assert_eq!(b["embeds"][0]["fields"][2]["value"], "2.50");

        let long = "x".repeat(5000);
        let b = discord_body(EVENT_ACTION, &json!({"action": "kick", "reason": long}));
        assert_eq!(
            b["embeds"][0]["description"]
                .as_str()
                .unwrap()
                .chars()
                .count(),
            4096
        );
    }

    #[test]
    fn envelope_shape() {
        let e = envelope("verdict", "evt_1", 5, json!({"a": 1}));
        assert_eq!(
            e,
            json!({"id": "evt_1", "type": "verdict", "created_ms": 5, "data": {"a": 1}})
        );
    }
}
