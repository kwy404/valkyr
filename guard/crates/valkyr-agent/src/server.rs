//! The IPC endpoint around [`Agent`].

use crate::agent::Agent;
use crate::AGENT;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use valkyr_ipc::auth::{Channel, Role, Token};
use valkyr_ipc::endpoint::{endpoint_path, token_path, Endpoint};
use valkyr_ipc::proto::{Request, Response};

/// Most simultaneous connections (the companion app plus a few games).
pub const MAX_CONNECTIONS: usize = 16;

/// Shared agent handle.
pub type Shared = Arc<Mutex<Agent>>;

struct Ctx {
    agent: Shared,
    token: Token,
    next_id: AtomicU64,
    open: AtomicUsize,
    game_owner: Mutex<Option<u64>>,
}

/// A running endpoint.
pub struct Running {
    /// Where clients connect.
    pub endpoint: Endpoint,
    /// Data directory.
    pub dir: PathBuf,
}

fn lock(a: &Shared) -> std::sync::MutexGuard<'_, Agent> {
    a.lock().unwrap_or_else(|p| p.into_inner())
}

fn serve_conn<S: Read + Write>(ctx: &Ctx, stream: S) {
    let id = ctx.next_id.fetch_add(1, Ordering::Relaxed);
    let mut ch = match Channel::accept(stream, &ctx.token, AGENT) {
        Ok(c) => c,
        Err(e) => {
            lock(&ctx.agent).log("warn", format!("rejected a local connection: {e}"));
            return;
        }
    };
    let role = ch.role();
    while let Ok(req) = ch.recv::<Request>() {
        let starts = matches!(req, Request::GameStart { .. });
        let ends = matches!(req, Request::GameEnd);
        let resp = {
            let mut owner = ctx.game_owner.lock().unwrap_or_else(|p| p.into_inner());
            let is_owner = *owner == Some(id);
            let blocked = role == Role::Game
                && matches!(req, Request::TierStatement { .. } | Request::GameEnd)
                && !is_owner;
            if blocked {
                Response::error(
                    "not_owner",
                    "this connection did not start the running game",
                )
            } else {
                let r = lock(&ctx.agent).handle(role, req);
                if starts
                    && matches!(
                        r,
                        Response::Admission(valkyr_tiers::Admission::Start { .. })
                    )
                {
                    *owner = Some(id);
                }
                if ends && is_owner {
                    *owner = None;
                }
                r
            }
        };
        if ch.send(&resp).is_err() {
            break;
        }
    }
    // A game that disconnects without GameEnd (crash, kill) still ends
    // its session, so the sensor never stays armed.
    let mut owner = ctx.game_owner.lock().unwrap_or_else(|p| p.into_inner());
    if *owner == Some(id) {
        *owner = None;
        lock(&ctx.agent).game_end();
    }
}

fn spawn_conn<S: Read + Write + Send + 'static>(ctx: Arc<Ctx>, stream: S) {
    if ctx.open.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
        ctx.open.fetch_sub(1, Ordering::SeqCst);
        return;
    }
    thread::spawn(move || {
        serve_conn(&ctx, stream);
        ctx.open.fetch_sub(1, Ordering::SeqCst);
    });
}

/// Starts the endpoint in background threads and returns once clients can
/// connect. Writes a fresh token and the endpoint file into `dir`.
pub fn start(agent: Shared, dir: &Path) -> std::io::Result<Running> {
    std::fs::create_dir_all(dir)?;
    let token = Token::generate().map_err(std::io::Error::other)?;
    token
        .store(&token_path(dir))
        .map_err(std::io::Error::other)?;
    let ctx = Arc::new(Ctx {
        agent: agent.clone(),
        token,
        next_id: AtomicU64::new(1),
        open: AtomicUsize::new(0),
        game_owner: Mutex::new(None),
    });
    {
        let agent = agent.clone();
        thread::spawn(move || loop {
            thread::sleep(Duration::from_secs(1));
            lock(&agent).tick();
        });
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("agent.sock");
        let _ = std::fs::remove_file(&path);
        let l = std::os::unix::net::UnixListener::bind(&path)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o660))?;
        let endpoint = Endpoint::Unix { path };
        endpoint.store(dir).map_err(std::io::Error::other)?;
        thread::spawn(move || {
            for s in l.incoming().flatten() {
                let _ = s.set_read_timeout(Some(Duration::from_secs(600)));
                spawn_conn(ctx.clone(), s);
            }
        });
        Ok(Running {
            endpoint,
            dir: dir.to_path_buf(),
        })
    }
    #[cfg(not(unix))]
    {
        let l = std::net::TcpListener::bind("127.0.0.1:0")?;
        let endpoint = Endpoint::Loopback {
            port: l.local_addr()?.port(),
        };
        endpoint.store(dir).map_err(std::io::Error::other)?;
        thread::spawn(move || {
            for s in l.incoming().flatten() {
                let _ = s.set_nodelay(true);
                let _ = s.set_read_timeout(Some(Duration::from_secs(600)));
                spawn_conn(ctx.clone(), s);
            }
        });
        Ok(Running {
            endpoint,
            dir: dir.to_path_buf(),
        })
    }
}

/// Removes the endpoint and token files (clean shutdown).
pub fn cleanup(dir: &Path) {
    let _ = std::fs::remove_file(endpoint_path(dir));
    let _ = std::fs::remove_file(token_path(dir));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensor::sim::SimSensor;
    use valkyr_driver_identity::{dev_seed, public_key_of};
    use valkyr_ipc::endpoint::connect;
    use valkyr_tiers::{GamePolicy, KernelMode};

    #[test]
    fn end_to_end_over_ipc() {
        let dir = std::env::temp_dir().join(format!("valkyr-srv-{}", std::process::id()));
        let (s, _) = SimSensor::new(dev_seed(), true);
        let agent = Arc::new(Mutex::new(Agent::new(
            None,
            Box::new(s),
            Some(public_key_of(&dev_seed())),
        )));
        start(agent.clone(), &dir).unwrap();
        let t = Duration::from_secs(5);
        let mut app = connect(&dir, Role::Companion, t).unwrap();
        assert!(app.peer().starts_with("valkyr-agent"));
        let r: Response = app
            .call(&Request::KernelConsent {
                accept: true,
                language: "es".into(),
            })
            .unwrap();
        assert_eq!(r, Response::Ok);
        {
            let mut game = connect(&dir, Role::Game, t).unwrap();
            let policy = GamePolicy {
                kernel: KernelMode::Optional,
                ..GamePolicy::new("arena", "Arena")
            };
            let r: Response = game
                .call(&Request::GameStart {
                    policy,
                    pid: 77,
                    has_client: true,
                })
                .unwrap();
            assert!(matches!(
                r,
                Response::Admission(valkyr_tiers::Admission::Start {
                    arm_kernel: true,
                    ..
                })
            ));
            let mut other = connect(&dir, Role::Game, t).unwrap();
            let r: Response = other.call(&Request::GameEnd).unwrap();
            assert!(
                matches!(r, Response::Error { .. }),
                "only the starting connection may end the game"
            );
            let r: Response = game
                .call(&Request::TierStatement {
                    session_id: "x".into(),
                    counter: 1,
                })
                .unwrap();
            assert!(matches!(r, Response::Statement(_)));
        } // game connection dropped without GameEnd
        let mut idle = false;
        for _ in 0..50 {
            let Response::Status(s) = app.call(&Request::Status).unwrap() else {
                panic!()
            };
            if s.game.is_none() {
                idle = true;
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(idle, "a dropped game connection ends the session");
        cleanup(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
