//! Valkyr for Bevy dedicated servers. Add `ValkyrPlugin`, send `ValkyrEvent`s from your systems and
//! read `ValkyrVerdict`s. A worker thread owns the network, the game schedule never blocks.
use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bevy_app::{App, Plugin, Update};
use bevy_ecs::event::{Event, EventReader, EventWriter};
use bevy_ecs::system::{Res, Resource};
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;

pub const ACTIONS: [&str; 7] = ["none", "log", "review", "shadow_queue", "kick", "restrict", "ban"];

pub fn rank(action: &str) -> usize {
    ACTIONS.iter().position(|a| *a == action).unwrap_or(0)
}

/// FNV-1a 64 of a stable account string. Use the Steam id unchanged when you have one.
pub fn player_id(account: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in account.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn sign_header(secret: &str, t_ms: u128, body: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("hmac key");
    mac.update(format!("{}.{}", t_ms, body).as_bytes());
    let hex: String = mac.finalize().into_bytes().iter().map(|b| format!("{:02x}", b)).collect();
    format!("t={},v1={}", t_ms, hex)
}

fn now_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

#[derive(Clone, Resource)]
pub struct ValkyrConfig {
    pub base_url: String,
    pub api_key: String,
    pub signing_secret: String,
    pub match_id: String,
    pub batch_size: usize,
    pub flush_ms: u64,
    pub poll_ms: u64,
    pub max_queue: usize,
    pub max_attempts: u32,
    pub retry_base_ms: u64,
    pub frame_hz: f64,
    pub min_action: String,
    pub enforce: bool,
}

impl Default for ValkyrConfig {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:7420".into(),
            api_key: "change-me".into(),
            signing_secret: String::new(),
            match_id: "bevy-main".into(),
            batch_size: 50,
            flush_ms: 500,
            poll_ms: 2000,
            max_queue: 5000,
            max_attempts: 5,
            retry_base_ms: 500,
            frame_hz: 4.0,
            min_action: "review".into(),
            enforce: false,
        }
    }
}

/// Events the game sends. Positions are in metres, y up (Bevy's convention already).
#[derive(Event, Clone, Debug)]
pub enum ValkyrEvent {
    Frame { player: u64, pos: [f32; 3], yaw: f32, pitch: f32, on_ground: bool },
    Shot { player: u64, weapon: u32, yaw: f32, pitch: f32, target: Option<u64>, bone: Option<String> },
    Economy { player: u64, resource: String, delta: f64, balance: f64, reason: String },
    Chat { player: u64, len: u32 },
}

/// Raised for every verdict at or above `min_action`. Apply it with your own kick or ban code,
/// but only when `enforce` is true.
#[derive(Event, Clone, Debug)]
pub struct ValkyrVerdict {
    pub player: u64,
    pub action: String,
    pub reason: String,
    pub enforce: bool,
}

#[derive(Resource)]
struct Channels {
    tx: Sender<Value>,
    rx: Mutex<Receiver<ValkyrVerdict>>,
}

pub struct ValkyrPlugin(pub ValkyrConfig);

impl Plugin for ValkyrPlugin {
    fn build(&self, app: &mut App) {
        let (tx, wrx) = channel::<Value>();
        let (vtx, rx) = channel::<ValkyrVerdict>();
        spawn_worker(self.0.clone(), wrx, vtx);
        app.insert_resource(self.0.clone())
            .insert_resource(Channels { tx, rx: Mutex::new(rx) })
            .add_event::<ValkyrEvent>()
            .add_event::<ValkyrVerdict>()
            .add_systems(Update, (forward_events, drain_verdicts));
    }
}

fn forward_events(mut reader: EventReader<ValkyrEvent>, ch: Res<Channels>, cfg: Res<ValkyrConfig>, mut last: bevy_ecs::system::Local<std::collections::HashMap<u64, u128>>) {
    let t = now_ms();
    for e in reader.read() {
        let v = match e {
            ValkyrEvent::Frame { player, pos, yaw, pitch, on_ground } => {
                let gap = (1000.0 / cfg.frame_hz) as u128;
                if last.get(player).map_or(false, |l| t - *l < gap) {
                    continue;
                }
                last.insert(*player, t);
                json!({"type":"frame","player":player,"seq":t as u64,"client_time_ms":t as u64,"server_time_ms":t as u64,
                       "position":{"x":pos[0],"y":pos[1],"z":pos[2]},"yaw":yaw,"pitch":pitch,"on_ground":on_ground,"jump":false})
            }
            ValkyrEvent::Shot { player, weapon, yaw, pitch, target, bone } => {
                let mut o = json!({"type":"shot","player":player,"server_time_ms":t as u64,"client_time_ms":t as u64,
                                   "weapon":weapon,"yaw":yaw,"pitch":pitch,"latency_ms":0});
                if let Some(tg) = target {
                    o["target"] = json!(tg);
                    o["bone"] = json!(bone.clone().unwrap_or_default());
                }
                o
            }
            ValkyrEvent::Economy { player, resource, delta, balance, reason } => {
                json!({"type":"economy","player":player,"server_time_ms":t as u64,"resource":resource,"delta":delta,"balance":balance,"reason":reason})
            }
            ValkyrEvent::Chat { player, len } => {
                json!({"type":"economy","player":player,"server_time_ms":t as u64,"resource":"chat_messages","delta":1,"balance":0,"reason":format!("len={}", len)})
            }
        };
        let _ = ch.tx.send(v);
    }
}

fn drain_verdicts(ch: Res<Channels>, mut out: EventWriter<ValkyrVerdict>) {
    if let Ok(rx) = ch.rx.lock() {
        while let Ok(v) = rx.try_recv() {
            out.send(v);
        }
    }
}

fn spawn_worker(cfg: ValkyrConfig, rx: Receiver<Value>, vtx: Sender<ValkyrVerdict>) {
    thread::spawn(move || {
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(5)).build();
        let queue: Arc<Mutex<VecDeque<Value>>> = Arc::new(Mutex::new(VecDeque::new()));
        let mut cursor: u64 = 0;
        let mut last_poll = now_ms();
        loop {
            let deadline = now_ms() + cfg.flush_ms as u128;
            while now_ms() < deadline {
                match rx.recv_timeout(Duration::from_millis(50)) {
                    Ok(v) => {
                        let mut q = queue.lock().unwrap();
                        if q.len() >= cfg.max_queue {
                            q.pop_front();
                        }
                        q.push_back(v);
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(_) => return,
                }
            }
            let batch: Vec<Value> = {
                let mut q = queue.lock().unwrap();
                let n = q.len().min(cfg.batch_size);
                q.drain(..n).collect()
            };
            if !batch.is_empty() {
                let body = json!({ "events": batch }).to_string();
                let url = format!("{}/v1/matches/{}/events", cfg.base_url, cfg.match_id);
                for attempt in 0..cfg.max_attempts {
                    let mut req = agent.post(&url).set("Authorization", &format!("Bearer {}", cfg.api_key)).set("Content-Type", "application/json");
                    if !cfg.signing_secret.is_empty() {
                        req = req.set("Valkyr-Signature", &sign_header(&cfg.signing_secret, now_ms(), &body));
                    }
                    match req.send_string(&body) {
                        Ok(r) => {
                            if let Ok(text) = r.into_string() {
                                emit(&text, "verdicts", &cfg, &vtx, &mut cursor);
                            }
                            break;
                        }
                        Err(ureq::Error::Status(c, _)) if c < 500 && c != 429 => break,
                        Err(_) => thread::sleep(Duration::from_millis(cfg.retry_base_ms << attempt)),
                    }
                }
            }
            if now_ms() - last_poll >= cfg.poll_ms as u128 {
                last_poll = now_ms();
                let url = format!("{}/v1/actions?since={}", cfg.base_url, cursor);
                if let Ok(r) = agent.get(&url).set("Authorization", &format!("Bearer {}", cfg.api_key)).call() {
                    if let Ok(text) = r.into_string() {
                        emit(&text, "actions", &cfg, &vtx, &mut cursor);
                    }
                }
            }
        }
    });
}

fn emit(text: &str, key: &str, cfg: &ValkyrConfig, vtx: &Sender<ValkyrVerdict>, cursor: &mut u64) {
    let v: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return,
    };
    if let Some(list) = v.get(key).and_then(|l| l.as_array()) {
        for item in list {
            let action = item.get("action").and_then(|a| a.as_str()).unwrap_or("none");
            if rank(action) < rank(&cfg.min_action) {
                continue;
            }
            if let Some(id) = item.get("id").and_then(|i| i.as_u64()) {
                *cursor = (*cursor).max(id);
            }
            let player = item.get("player").and_then(|p| p.as_u64()).unwrap_or(0);
            let reason = item.get("reason").and_then(|r| r.as_str()).unwrap_or("").to_string();
            let _ = vtx.send(ValkyrVerdict { player, action: action.into(), reason, enforce: cfg.enforce });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_and_signature() {
        assert_eq!(player_id("valkyr"), 10993481095083297986);
        let h = sign_header("my-shared-secret", 1700000000000, "{\"id\":\"evt_1\",\"type\":\"verdict\",\"created_ms\":1,\"data\":{}}");
        assert_eq!(h, "t=1700000000000,v1=6afdb0aedcdad0a878345d218ace04b398d65bee1339fe40a57f9f9b7168c542");
        assert!(rank("ban") > rank("kick"));
    }
}
