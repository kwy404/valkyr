//! Demo mode: realistic history plus a simulated game that talks to the
//! agent through the real IPC endpoint, for trying the companion app
//! without a game.

use crate::agent::Agent;
use crate::now_unix;
use crate::sensor::sim::Injector;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;
use valkyr_ipc::auth::Role;
use valkyr_ipc::proto::{GameEntry, Request, Response, SessionRecord};
use valkyr_sensor_proto::event::{Event, EventKind};
use valkyr_tiers::{GamePolicy, KernelMode, KernelSummary, Tier};

fn games() -> Vec<GamePolicy> {
    vec![
        GamePolicy {
            kernel: KernelMode::Optional,
            ..GamePolicy::new("skyline-arena", "Skyline Arena")
        },
        GamePolicy {
            kernel: KernelMode::Required,
            ..GamePolicy::new("iron-circuit", "Iron Circuit Ranked")
        },
        GamePolicy::new("lantern-coop", "Lantern Co-op"),
    ]
}

/// Fills history with sample sessions.
pub fn seed(agent: &mut Agent) {
    let now = now_unix();
    let g = games();
    let mut sessions = Vec::new();
    for i in 0..9u64 {
        let p = &g[(i % 3) as usize];
        let start = now - (i + 1) * 26_000;
        let kernel = (p.kernel != KernelMode::Off && i % 2 == 0).then(|| KernelSummary {
            handles_stripped: if i == 4 { 3 } else { 0 },
            batches: 40 + i * 7,
            last_seq: 40 + i * 7,
            ..Default::default()
        });
        sessions.push(SessionRecord {
            game: p.id.clone(),
            name: p.name.clone(),
            started_at: start,
            ended_at: Some(start + 1800 + i * 600),
            tier: if kernel.is_some() {
                Tier::Kernel
            } else {
                Tier::ClientUser
            },
            heartbeats: 120 + i * 31,
            kernel,
        });
    }
    sessions.reverse();
    let entries = g
        .into_iter()
        .map(|policy| GameEntry {
            policy,
            last_played: Some(now - 26_000),
        })
        .collect();
    agent.seed_demo(sessions, entries);
}

/// Runs a simulated game forever: plays for a while, rests, repeats.
pub fn simulate_game(dir: PathBuf, injector: Injector) {
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(6));
        let Ok(mut ch) = valkyr_ipc::endpoint::connect(&dir, Role::Game, Duration::from_secs(5))
        else {
            continue;
        };
        let policy = games().remove(0);
        let pid = std::process::id();
        let Ok(Response::Admission(_)) = ch.call::<_, Response>(&Request::GameStart {
            policy,
            pid,
            has_client: true,
        }) else {
            continue;
        };
        for counter in 1..=60u64 {
            if counter % 17 == 0 {
                if let Ok(mut r) = injector.lock() {
                    let mut e = Event::new(
                        EventKind::HandleStripped,
                        counter,
                        pid,
                        4000 + counter as u32,
                    )
                    .with_name_bytes(b"memscan.exe");
                    e.desired = 0x38;
                    e.stripped = 0x38;
                    r.push(e);
                }
            }
            let req = Request::TierStatement {
                session_id: "demo".into(),
                counter,
            };
            if ch.call::<_, Response>(&req).is_err() {
                break;
            }
            thread::sleep(Duration::from_secs(2));
        }
        let _ = ch.call::<_, Response>(&Request::GameEnd);
        thread::sleep(Duration::from_secs(20));
    });
}
