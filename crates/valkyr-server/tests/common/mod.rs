//! Shared helpers for the integration tests: a server on 127.0.0.1:0 and a
//! tiny local webhook receiver.

#![allow(dead_code)]

use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use valkyr_core::{Event, Frame, Vec3};
use valkyr_server::http_client::{request, HttpResponse};
use valkyr_server::{Running, ServerConfig};

pub const INGEST: &str = "ingest-key-0123456789abcdef";
pub const READ: &str = "read-key-0123456789abcdef";
pub const ADMIN: &str = "admin-key-0123456789abcdef";
pub const JUROR1: &str = "juror1-key-0123456789abcdef";
pub const REVIEW_FREE: &str = "review-key-0123456789abcdef";
pub const MODERATOR: &str = "moderator-key-0123456789abcdef";
pub const SECRET: &str = "webhook-secret-0123456789abcdef";

pub fn keys_toml() -> String {
    format!(
        r#"
[[keys]]
name = "game"
key = "{INGEST}"
roles = ["ingest"]
[[keys]]
name = "dash"
key = "{READ}"
role = "read"
[[keys]]
name = "ops"
key = "{ADMIN}"
roles = ["admin"]
[[keys]]
name = "juror-1"
key = "{JUROR1}"
roles = ["review"]
juror = 1
[[keys]]
name = "reviewers"
key = "{REVIEW_FREE}"
roles = ["review"]
[[keys]]
name = "moderation"
key = "{MODERATOR}"
roles = ["moderator"]
"#
    )
}

/// Engine policy that enforces quickly so tests stay short.
pub const FAST_POLICY: &str = r#"
[engine.trust.policy]
log = 0.1
review = 0.3
shadow_queue = 0.5
kick = 0.6
restrict = 0.9999
min_rules_for_enforcement = 2
"#;

pub fn start(extra: &str) -> Running {
    let text = format!(
        "[server]\nbind = \"127.0.0.1:0\"\nworkers = 3\n{extra}\n{}",
        keys_toml()
    );
    let cfg = ServerConfig::from_toml(&text).expect("test config");
    valkyr_server::start(cfg).expect("server starts")
}

pub fn call(
    srv: &Running,
    method: &str,
    path: &str,
    key: Option<&str>,
    body: Option<&Value>,
) -> (u16, Value) {
    let r = raw(
        srv,
        method,
        path,
        key,
        body.map(|b| serde_json::to_vec(b).unwrap()).as_deref(),
    );
    let v = if r.body.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&r.body).unwrap_or(Value::String(r.text()))
    };
    (r.status, v)
}

pub fn raw(
    srv: &Running,
    method: &str,
    path: &str,
    key: Option<&str>,
    body: Option<&[u8]>,
) -> HttpResponse {
    let auth = key.map(|k| format!("Bearer {k}"));
    let mut headers: Vec<(&str, &str)> = Vec::new();
    if let Some(a) = &auth {
        headers.push(("Authorization", a.as_str()));
    }
    if body.is_some() {
        headers.push(("Content-Type", "application/json"));
    }
    request(
        method,
        &format!("{}{}", srv.url(), path),
        &headers,
        body.unwrap_or(&[]),
        Duration::from_secs(20),
    )
    .expect("request")
}

pub fn frame(player: u64, i: u64, x: f64, pitch: f64) -> Event {
    Event::Frame(Frame {
        player,
        seq: i,
        client_time_ms: i * 50,
        server_time_ms: i * 50 + 30,
        position: Vec3::new(x, 0.0, 0.0),
        yaw: 0.0,
        pitch,
        on_ground: true,
        jump: false,
    })
}

/// A player that moves at 20 m/s and once looks 120 degrees up: two
/// distinct rules, enough for the fast policy to kick.
pub fn cheater_events(player: u64, n: u64) -> Vec<Event> {
    (0..n)
        .map(|i| frame(player, i, i as f64, if i == n / 2 { 120.0 } else { 0.0 }))
        .collect()
}

/// An honest player walking at 4 m/s.
pub fn honest_events(player: u64, n: u64) -> Vec<Event> {
    (0..n)
        .map(|i| frame(player, i, i as f64 * 0.2, 0.0))
        .collect()
}

pub fn batch(events: &[Event]) -> Value {
    serde_json::json!({ "events": events })
}

/// One received webhook request.
#[derive(Clone, Debug)]
pub struct Received {
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub status_sent: u16,
}

impl Received {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// A local HTTP receiver. Answers with `statuses[i]` for the i-th request
/// (the last one repeats).
pub struct Receiver {
    pub url: String,
    pub got: Arc<Mutex<Vec<Received>>>,
}

impl Receiver {
    pub fn start(statuses: Vec<u16>) -> Receiver {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/hook", l.local_addr().unwrap());
        let got: Arc<Mutex<Vec<Received>>> = Arc::default();
        let g = got.clone();
        std::thread::spawn(move || {
            for (n, s) in l.incoming().enumerate() {
                let Ok(mut s) = s else { continue };
                s.set_read_timeout(Some(Duration::from_secs(5))).ok();
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                if r.read_line(&mut line).is_err() {
                    continue;
                }
                let mut headers = Vec::new();
                let mut len = 0usize;
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap_or(0) == 0 {
                        break;
                    }
                    let h = h.trim_end().to_string();
                    if h.is_empty() {
                        break;
                    }
                    if let Some((k, v)) = h.split_once(':') {
                        if k.eq_ignore_ascii_case("content-length") {
                            len = v.trim().parse().unwrap_or(0);
                        }
                        headers.push((k.trim().to_string(), v.trim().to_string()));
                    }
                }
                let mut body = vec![0u8; len];
                let _ = r.read_exact(&mut body);
                let status = *statuses.get(n).or(statuses.last()).unwrap_or(&200);
                g.lock().unwrap().push(Received {
                    headers,
                    body,
                    status_sent: status,
                });
                let _ = write!(
                    s,
                    "HTTP/1.1 {status} X\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
                );
            }
        });
        Receiver { url, got }
    }

    pub fn wait_for(&self, n: usize, timeout: Duration) -> Vec<Received> {
        let start = Instant::now();
        loop {
            let g = self.got.lock().unwrap().clone();
            if g.len() >= n || start.elapsed() > timeout {
                return g;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

pub fn temp_dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!(
        "valkyr-{tag}-{}",
        valkyr_server::hex::random_hex(6).unwrap()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Start of the manual clock used by [`start_clock`].
pub const T0: u64 = 1_764_849_600_000;

/// A server whose wall clock is the returned counter (Unix ms).
pub fn start_clock(extra: &str) -> (Running, Arc<std::sync::atomic::AtomicU64>) {
    use std::sync::atomic::{AtomicU64, Ordering};
    let clock = Arc::new(AtomicU64::new(T0));
    let c = clock.clone();
    let text = format!(
        "[server]\nbind = \"127.0.0.1:0\"\nworkers = 3\n{extra}\n{}",
        keys_toml()
    );
    let cfg = ServerConfig::from_toml(&text).expect("test config");
    let srv =
        valkyr_server::start_with_clock(cfg, Some(Arc::new(move || c.load(Ordering::SeqCst))))
            .expect("server starts");
    (srv, clock)
}

/// A JSON request with extra headers; returns the raw response.
pub fn call_with(
    srv: &Running,
    method: &str,
    path: &str,
    key: &str,
    body: Option<&Value>,
    extra: &[(&str, &str)],
) -> HttpResponse {
    let auth = format!("Bearer {key}");
    let mut headers: Vec<(&str, &str)> = vec![("Authorization", auth.as_str())];
    if body.is_some() {
        headers.push(("Content-Type", "application/json"));
    }
    headers.extend_from_slice(extra);
    let bytes = body
        .map(|b| serde_json::to_vec(b).unwrap())
        .unwrap_or_default();
    request(
        method,
        &format!("{}{}", srv.url(), path),
        &headers,
        &bytes,
        Duration::from_secs(20),
    )
    .expect("request")
}

/// Response header by lower case name.
pub fn header<'a>(r: &'a HttpResponse, name: &str) -> Option<&'a str> {
    r.headers
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

/// Response body as JSON.
pub fn json(r: &HttpResponse) -> Value {
    serde_json::from_slice(&r.body).unwrap_or(Value::Null)
}
