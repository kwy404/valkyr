//! Arma 3 extension for Valkyr. SQF calls `"valkyr" callExtension [function, [args]]`.
//!
//! Functions: init, spawn, frame, shot, economy, counter, signal, ping, endmatch, poll, stats.
//! Batching, rate limiting, retries and signing run on a worker thread so the server frame never
//! waits for the network. `poll` returns queued verdicts as lines `uid|action|reason`.
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;
use std::collections::{HashMap, VecDeque};
use std::ffi::{c_char, CStr, CString};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Default)]
struct Config {
    base_url: String,
    api_key: String,
    secret: String,
    match_id: String,
    batch: usize,
    frame_hz: f64,
    max_eps: u32,
    max_queue: usize,
    min_rank: u8,
}

#[derive(Default)]
struct State {
    cfg: Config,
    queue: VecDeque<Value>,
    verdicts: VecDeque<String>,
    seq: HashMap<u64, u64>,
    last_frame: HashMap<u64, u128>,
    budget: HashMap<u64, (u64, u32)>,
    counters: HashMap<String, f64>,
    cursor: u64,
    sent: u64,
    dropped: u64,
    started: bool,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(State::default()))
}

fn now_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

/// `t=<ms>,v1=<hex HMAC-SHA256(secret, "<t>.<body>")>`
pub fn sign_header(secret: &str, t_ms: u128, body: &[u8]) -> String {
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("hmac key");
    m.update(t_ms.to_string().as_bytes());
    m.update(b".");
    m.update(body);
    let d = m.finalize().into_bytes();
    let hex: String = d.iter().map(|b| format!("{b:02x}")).collect();
    format!("t={t_ms},v1={hex}")
}

fn rank(a: &str) -> u8 {
    ["none", "log", "review", "shadow_queue", "kick", "restrict", "ban"].iter().position(|x| *x == a).unwrap_or(0) as u8
}

fn uid(s: &str) -> u64 {
    s.trim().trim_matches('"').parse().unwrap_or(0)
}

fn f(s: &str) -> f64 {
    s.trim().trim_matches('"').parse().unwrap_or(0.0)
}

fn push(st: &mut State, ev: Value) {
    if st.queue.len() >= st.cfg.max_queue {
        st.queue.pop_front();
        st.dropped += 1;
    }
    st.queue.push_back(ev);
}

fn allow(st: &mut State, player: u64) -> bool {
    let sec = (now_ms() / 1000) as u64;
    let e = st.budget.entry(player).or_insert((sec, 0));
    if e.0 != sec {
        *e = (sec, 0);
    }
    e.1 += 1;
    e.1 <= st.cfg.max_eps
}

/// Handles one call and returns the text for SQF.
pub fn call(function: &str, args: &[String]) -> String {
    let mut guard = state().lock().unwrap();
    let st = &mut *guard;
    let a = |i: usize| args.get(i).map(|s| s.as_str()).unwrap_or("");
    let t = now_ms() as u64;
    match function {
        "init" => {
            st.cfg = Config {
                base_url: a(0).trim_matches('"').trim_end_matches('/').to_string(),
                api_key: a(1).trim_matches('"').to_string(),
                secret: a(2).trim_matches('"').to_string(),
                match_id: a(3).trim_matches('"').to_string(),
                batch: 50,
                frame_hz: 1.0,
                max_eps: 30,
                max_queue: 4000,
                min_rank: rank(a(4).trim_matches('"')),
            };
            if !st.started {
                st.started = true;
                thread::spawn(worker);
            }
            "ok".into()
        }
        "spawn" => {
            let p = uid(a(0));
            push(st, json!({"type":"spawn","player":p,"server_time_ms":t,"position":{"x":f(a(1)),"y":f(a(3)),"z":f(a(2))},"team":uid(a(4))}));
            "ok".into()
        }
        "frame" => {
            let p = uid(a(0));
            let now = now_ms();
            let min = (1000.0 / st.cfg.frame_hz.max(0.1)) as u128;
            if now - st.last_frame.get(&p).copied().unwrap_or(0) < min {
                return "limited".into();
            }
            st.last_frame.insert(p, now);
            let seq = st.seq.entry(p).or_insert(0);
            let s = *seq;
            *seq += 1;
            // Arma: x east, y north, z up. Valkyr: y up, so swap y and z.
            push(st, json!({"type":"frame","player":p,"seq":s,"client_time_ms":t,"server_time_ms":t,
                "position":{"x":f(a(1)),"y":f(a(3)),"z":f(a(2))},"yaw":f(a(4)),"pitch":0,
                "on_ground":a(5)=="true","jump":false}));
            "ok".into()
        }
        "shot" => {
            let p = uid(a(0));
            if allow(st, p) {
                let mut ev = json!({"type":"shot","player":p,"server_time_ms":t,"client_time_ms":t,"weapon":uid(a(1)),
                    "yaw":f(a(2)),"pitch":0,"latency_ms":uid(a(4))});
                let target = uid(a(3));
                if target != 0 {
                    ev["target"] = json!(target);
                }
                push(st, ev);
            }
            "ok".into()
        }
        "economy" => {
            let p = uid(a(0));
            if allow(st, p) {
                push(st, json!({"type":"economy","player":p,"server_time_ms":t,"resource":a(1).trim_matches('"'),
                    "delta":f(a(2)),"balance":f(a(3)),"reason":a(4).trim_matches('"').chars().take(64).collect::<String>()}));
            }
            "ok".into()
        }
        "counter" => {
            // kills, deaths, chat_messages: a running count per player and resource
            let p = uid(a(0));
            let res = a(1).trim_matches('"').to_string();
            let n = st.counters.entry(format!("{p}:{res}")).or_insert(0.0);
            *n += 1.0;
            let n = *n;
            if allow(st, p) {
                push(st, json!({"type":"economy","player":p,"server_time_ms":t,"resource":res,"delta":1,"balance":n,"reason":a(2).trim_matches('"')}));
            }
            "ok".into()
        }
        "signal" => {
            let p = uid(a(0));
            push(st, json!({"type":"client","player":p,"server_time_ms":t,"problems":[],"signals":[a(1).trim_matches('"')]}));
            "ok".into()
        }
        "ping" => {
            let p = uid(a(0));
            if f(a(1)) > 250.0 && allow(st, p) {
                push(st, json!({"type":"client","player":p,"server_time_ms":t,"problems":[],"signals":["high_ping"]}));
            }
            "ok".into()
        }
        "endmatch" => {
            push(st, json!({"type":"match_end","server_time_ms":t}));
            "ok".into()
        }
        "poll" => {
            let mut out = String::new();
            while let Some(l) = st.verdicts.pop_front() {
                out.push_str(&l);
                out.push('\n');
            }
            out
        }
        "stats" => format!("sent={} dropped={} queued={}", st.sent, st.dropped, st.queue.len()),
        _ => "unknown".into(),
    }
}

fn request(cfg_url: &str, key: &str, secret: &str, method: &str, path: &str, body: Option<String>) -> Option<String> {
    let url = format!("{cfg_url}{path}");
    let mut delay = 500u64;
    for attempt in 1..=5 {
        let mut req = ureq::request(method, &url).timeout(Duration::from_secs(5)).set("Authorization", &format!("Bearer {key}"));
        if let Some(b) = &body {
            req = req.set("Content-Type", "application/json");
            if !secret.is_empty() {
                req = req.set("Valkyr-Signature", &sign_header(secret, now_ms(), b.as_bytes()));
            }
        }
        let res = match &body {
            Some(b) => req.send_string(b),
            None => req.call(),
        };
        match res {
            Ok(r) => return r.into_string().ok(),
            Err(ureq::Error::Status(code, _)) if code != 429 && code < 500 => return None,
            Err(_) => {}
        }
        if attempt < 5 {
            thread::sleep(Duration::from_millis(delay));
            delay *= 2;
        }
    }
    None
}

fn handle_verdicts(st: &mut State, list: &[Value]) {
    for v in list {
        let action = v["action"].as_str().unwrap_or("none");
        if rank(action) < st.cfg.min_rank {
            continue;
        }
        let player = v["player"].as_u64().unwrap_or(0);
        let reason = v["reason"].as_str().unwrap_or("").replace(['\n', '|'], " ");
        st.verdicts.push_back(format!("{player}|{action}|{reason}"));
        if st.verdicts.len() > 500 {
            st.verdicts.pop_front();
        }
    }
}

fn worker() {
    let mut last_poll = 0u128;
    loop {
        thread::sleep(Duration::from_millis(500));
        let (url, key, secret, match_id, batch, cursor) = {
            let st = state().lock().unwrap();
            (st.cfg.base_url.clone(), st.cfg.api_key.clone(), st.cfg.secret.clone(), st.cfg.match_id.clone(), st.cfg.batch, st.cursor)
        };
        loop {
            let events: Vec<Value> = {
                let mut st = state().lock().unwrap();
                let n = batch.min(st.queue.len());
                st.queue.drain(..n).collect()
            };
            if events.is_empty() {
                break;
            }
            let body = json!({ "events": events }).to_string();
            let res = request(&url, &key, &secret, "POST", &format!("/v1/matches/{match_id}/events"), Some(body));
            let mut st = state().lock().unwrap();
            match res {
                Some(text) => {
                    st.sent += events.len() as u64;
                    if let Ok(v) = serde_json::from_str::<Value>(&text) {
                        if let Some(list) = v["verdicts"].as_array() {
                            handle_verdicts(&mut st, list);
                        }
                    }
                }
                None => st.dropped += events.len() as u64,
            }
        }
        if now_ms() - last_poll >= 2000 {
            last_poll = now_ms();
            if let Some(text) = request(&url, &key, &secret, "GET", &format!("/v1/actions?since={cursor}"), None) {
                if let Ok(v) = serde_json::from_str::<Value>(&text) {
                    let mut st = state().lock().unwrap();
                    let mut list = Vec::new();
                    for a in v["actions"].as_array().cloned().unwrap_or_default() {
                        if let Some(id) = a["id"].as_u64() {
                            st.cursor = st.cursor.max(id);
                        }
                        list.push(a);
                    }
                    handle_verdicts(&mut st, &list);
                }
            }
        }
    }
}

fn write_out(output: *mut c_char, size: usize, text: &str) {
    if output.is_null() || size == 0 {
        return;
    }
    let bytes = text.as_bytes();
    let n = bytes.len().min(size - 1);
    // SAFETY: the host passes a writable buffer of `size` bytes.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), output as *mut u8, n);
        *output.add(n) = 0;
    }
}

/// # Safety
/// `output` must point to `size` writable bytes, `function` to a NUL terminated string.
#[no_mangle]
pub unsafe extern "system" fn RVExtension(output: *mut c_char, size: i32, function: *const c_char) {
    let f = if function.is_null() { String::new() } else { CStr::from_ptr(function).to_string_lossy().into_owned() };
    write_out(output, size as usize, &call(&f, &[]));
}

/// # Safety
/// Pointers as given by the Arma 3 extension interface; `args` holds `argc` C strings.
#[no_mangle]
pub unsafe extern "system" fn RVExtensionArgs(output: *mut c_char, size: i32, function: *const c_char, args: *const *const c_char, argc: i32) -> i32 {
    let f = if function.is_null() { String::new() } else { CStr::from_ptr(function).to_string_lossy().into_owned() };
    let mut v = Vec::new();
    for i in 0..argc.max(0) as isize {
        let p = *args.offset(i);
        if !p.is_null() {
            v.push(CStr::from_ptr(p).to_string_lossy().into_owned());
        }
    }
    write_out(output, size as usize, &call(&f, &v));
    0
}

/// # Safety
/// `output` must point to `size` writable bytes.
#[no_mangle]
pub unsafe extern "system" fn RVExtensionVersion(output: *mut c_char, size: i32) {
    let _ = CString::new("valkyr 0.1.0");
    write_out(output, size as usize, "valkyr 0.1.0");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_vector() {
        let body = br#"{"id":"evt_1","type":"verdict","created_ms":1,"data":{}}"#;
        assert_eq!(
            sign_header("my-shared-secret", 1700000000000, body),
            "t=1700000000000,v1=6afdb0aedcdad0a878345d218ace04b398d65bee1339fe40a57f9f9b7168c542"
        );
    }

    #[test]
    fn events_are_queued_and_limited() {
        call("init", &["http://127.0.0.1:1".into(), "k".into(), "".into(), "m".into(), "review".into()]);
        assert_eq!(call("frame", &["76561198000000001".into(), "1".into(), "2".into(), "3".into(), "90".into(), "true".into()]), "ok");
        assert_eq!(call("frame", &["76561198000000001".into(), "1".into(), "2".into(), "3".into(), "90".into(), "true".into()]), "limited");
        call("counter", &["76561198000000001".into(), "kills".into(), "".into()]);
        let s = call("stats", &[]);
        assert!(s.contains("queued") && s.contains("dropped=0"), "{s}");
    }

    #[test]
    fn verdict_lines() {
        let mut st = State::default();
        st.cfg.min_rank = rank("review");
        handle_verdicts(&mut st, &[json!({"player":7,"action":"log"}), json!({"player":7,"action":"kick","reason":"a|b"})]);
        assert_eq!(st.verdicts.len(), 1);
        assert_eq!(st.verdicts[0], "7|kick|a b");
    }
}
