//! Live push over Server-Sent Events (`GET /v1/stream`).
//!
//! Every event that goes to webhooks (verdicts, actions, kicks, warnings,
//! bans, waves, appeals, guard signals, closed review cases) is also
//! published here, without the webhook `min_action` filter. Each stream
//! runs on its own thread (at most `stream.max_clients`) and owns a bounded
//! buffer of `stream.buffer` events: a client too slow to keep up loses the
//! overflow and gets a `stream.dropped` event with the count. A comment
//! line (`: keepalive`) is written every `stream.heartbeat_secs` so proxies
//! keep the connection open and dead clients are noticed.
//!
//! Wire format of one event:
//!
//! ```text
//! id: 42
//! event: ban.created
//! data: {"id":"evt_...","type":"ban.created","created_ms":...,"data":{...}}
//!
//! ```
//!
//! The data line is the same envelope a json webhook receives.

use serde_json::Value;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use valkyr_core::PlayerId;

/// One published event.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamEvent {
    /// Increasing id (SSE `id:` line).
    pub id: u64,
    /// Event type.
    pub kind: String,
    /// Player the event is about, if any.
    pub player: Option<PlayerId>,
    /// Match the event is about, if any.
    pub match_id: Option<String>,
    /// Envelope JSON.
    pub json: String,
}

/// What a stream wants to see.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    /// Event types; `ban` matches every `ban.*` type. Empty: all.
    pub types: Vec<String>,
    /// Only events about this player.
    pub player: Option<PlayerId>,
    /// Only events about this match.
    pub match_id: Option<String>,
}

impl Filter {
    /// True when the event passes the filter.
    pub fn accepts(&self, e: &StreamEvent) -> bool {
        let type_ok = self.types.is_empty()
            || self.types.iter().any(|t| {
                e.kind == *t
                    || (e.kind.len() > t.len()
                        && e.kind.starts_with(t.as_str())
                        && e.kind.as_bytes()[t.len()] == b'.')
            });
        type_ok
            && self.player.is_none_or_eq(e.player)
            && match &self.match_id {
                None => true,
                Some(m) => e.match_id.as_deref() == Some(m.as_str()),
            }
    }
}

trait OptEq {
    fn is_none_or_eq(&self, other: Option<PlayerId>) -> bool;
}

impl OptEq for Option<PlayerId> {
    fn is_none_or_eq(&self, other: Option<PlayerId>) -> bool {
        match self {
            None => true,
            Some(p) => other == Some(*p),
        }
    }
}

struct Client {
    id: u64,
    filter: Filter,
    tx: SyncSender<Arc<StreamEvent>>,
    dropped: Arc<AtomicU64>,
}

/// Fan out of events to live streams.
pub struct Hub {
    clients: Mutex<Vec<Client>>,
    next_event: AtomicU64,
    next_client: AtomicU64,
    max_clients: usize,
    buffer: usize,
}

impl std::fmt::Debug for Hub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hub")
            .field("clients", &self.len())
            .finish_non_exhaustive()
    }
}

/// A subscription returned by [`Hub::subscribe`].
#[derive(Debug)]
pub struct Subscription {
    /// Client id (for [`Hub::unsubscribe`]).
    pub id: u64,
    /// Events for this client.
    pub rx: Receiver<Arc<StreamEvent>>,
    /// Events lost because the buffer was full, reset when reported.
    pub dropped: Arc<AtomicU64>,
}

/// The player and match an event is about, read from its data.
pub fn subject(data: &Value) -> (Option<PlayerId>, Option<String>) {
    let player = ["player", "suspect"]
        .iter()
        .find_map(|k| data[*k].as_u64())
        .or_else(|| data["verdict"]["player"].as_u64());
    let m = data["match_id"].as_str().map(String::from);
    (player, m)
}

impl Hub {
    /// New hub.
    pub fn new(max_clients: usize, buffer: usize) -> Hub {
        Hub {
            clients: Mutex::new(Vec::new()),
            next_event: AtomicU64::new(1),
            next_client: AtomicU64::new(1),
            max_clients,
            buffer: buffer.max(1),
        }
    }

    /// Live streams.
    pub fn len(&self) -> usize {
        self.clients.lock().unwrap_or_else(|p| p.into_inner()).len()
    }

    /// True without live streams.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Registers a stream. `None` when `max_clients` streams are live.
    pub fn subscribe(&self, filter: Filter) -> Option<Subscription> {
        let mut c = self.clients.lock().unwrap_or_else(|p| p.into_inner());
        if c.len() >= self.max_clients {
            return None;
        }
        let (tx, rx) = sync_channel(self.buffer);
        let id = self.next_client.fetch_add(1, Ordering::Relaxed);
        let dropped = Arc::new(AtomicU64::new(0));
        c.push(Client {
            id,
            filter,
            tx,
            dropped: dropped.clone(),
        });
        Some(Subscription { id, rx, dropped })
    }

    /// Removes a stream.
    pub fn unsubscribe(&self, id: u64) {
        self.clients
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .retain(|c| c.id != id);
    }

    /// Publishes an envelope of type `kind`.
    pub fn publish(&self, kind: &str, data: &Value, envelope: &Value) {
        let mut c = self.clients.lock().unwrap_or_else(|p| p.into_inner());
        if c.is_empty() {
            return;
        }
        let (player, match_id) = subject(data);
        let ev = Arc::new(StreamEvent {
            id: self.next_event.fetch_add(1, Ordering::Relaxed),
            kind: kind.to_string(),
            player,
            match_id,
            json: envelope.to_string(),
        });
        c.retain(|cl| {
            if !cl.filter.accepts(&ev) {
                return true;
            }
            match cl.tx.try_send(ev.clone()) {
                Ok(()) => true,
                Err(TrySendError::Full(_)) => {
                    cl.dropped.fetch_add(1, Ordering::Relaxed);
                    true
                }
                Err(TrySendError::Disconnected(_)) => false,
            }
        });
    }
}

/// Formats one event in SSE wire format.
pub fn format_event(e: &StreamEvent) -> String {
    format!("id: {}\nevent: {}\ndata: {}\n\n", e.id, e.kind, e.json)
}

/// Writes the response head and events until the client goes away or
/// `stop` is set. Unsubscribes on return.
pub fn pump(
    hub: &Hub,
    sub: Subscription,
    mut out: Box<dyn Write + Send>,
    heartbeat: Duration,
    stop: &AtomicBool,
) {
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\n\
                Cache-Control: no-store\r\nConnection: close\r\nX-Accel-Buffering: no\r\n\
                X-Content-Type-Options: nosniff\r\n\r\n: valkyr stream\nretry: 3000\n\n";
    let mut ok = out.write_all(head.as_bytes()).is_ok() && out.flush().is_ok();
    let mut last = Instant::now();
    while ok && !stop.load(Ordering::Relaxed) {
        let wait = Duration::from_millis(250).min(heartbeat);
        let msg = match sub.rx.recv_timeout(wait) {
            Ok(ev) => {
                let mut s = String::new();
                let lost = sub.dropped.swap(0, Ordering::Relaxed);
                if lost > 0 {
                    s.push_str(&format!(
                        "event: stream.dropped\ndata: {{\"dropped\":{lost}}}\n\n"
                    ));
                }
                s.push_str(&format_event(&ev));
                Some(s)
            }
            Err(RecvTimeoutError::Timeout) if last.elapsed() >= heartbeat => {
                Some(format!(": keepalive {}\n\n", crate::now_ms()))
            }
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if let Some(m) = msg {
            ok = out.write_all(m.as_bytes()).is_ok() && out.flush().is_ok();
            last = Instant::now();
        }
    }
    hub.unsubscribe(sub.id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ev(kind: &str, player: Option<u64>, m: Option<&str>) -> StreamEvent {
        StreamEvent {
            id: 1,
            kind: kind.into(),
            player,
            match_id: m.map(String::from),
            json: "{}".into(),
        }
    }

    #[test]
    fn filters() {
        let f = Filter {
            types: vec!["ban".into(), "verdict".into()],
            player: Some(7),
            match_id: None,
        };
        assert!(f.accepts(&ev("ban.created", Some(7), None)));
        assert!(f.accepts(&ev("verdict", Some(7), Some("m"))));
        assert!(!f.accepts(&ev("bans", Some(7), None)));
        assert!(!f.accepts(&ev("ban.created", Some(8), None)));
        assert!(!f.accepts(&ev("kick", Some(7), None)));
        let m = Filter {
            match_id: Some("m1".into()),
            ..Filter::default()
        };
        assert!(m.accepts(&ev("kick", None, Some("m1"))));
        assert!(!m.accepts(&ev("kick", None, None)));
        assert_eq!(
            subject(&json!({"verdict": {"player": 3}, "match_id": "x"})),
            (Some(3), Some("x".into()))
        );
        assert_eq!(subject(&json!({"suspect": 4})), (Some(4), None));
    }

    #[test]
    fn bounded_buffers_and_cap() {
        let hub = Hub::new(1, 2);
        let s = hub.subscribe(Filter::default()).unwrap();
        assert!(hub.subscribe(Filter::default()).is_none(), "cap");
        for _ in 0..5 {
            hub.publish(
                "verdict",
                &json!({"player": 1}),
                &json!({"type": "verdict"}),
            );
        }
        assert_eq!(s.rx.try_iter().count(), 2);
        assert_eq!(s.dropped.load(Ordering::Relaxed), 3);
        drop(s);
        hub.publish("verdict", &json!({}), &json!({}));
        assert!(hub.is_empty(), "disconnected clients are removed");
        let line = format_event(&StreamEvent {
            id: 9,
            kind: "kick".into(),
            player: None,
            match_id: None,
            json: "{\"a\":1}".into(),
        });
        assert_eq!(line, "id: 9\nevent: kick\ndata: {\"a\":1}\n\n");
    }
}
