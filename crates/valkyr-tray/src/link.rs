//! Background connection to the agent.
//!
//! One thread owns the authenticated channel. It refreshes the status
//! every two seconds and the rest every ten, forwards commands from the
//! dashboard and the menu, reconnects when the agent restarts, and
//! publishes a [`Snapshot`] whenever something changed.

use serde::Serialize;
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use valkyr_ipc::auth::Role;
use valkyr_ipc::proto::{
    GameEntry, LogLine, PrivacyItem, Request, Response, SessionRecord, StatusView,
};

/// Everything the app shows about the agent.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Snapshot {
    /// The channel is up.
    pub connected: bool,
    /// Latest status.
    pub status: Option<StatusView>,
    /// Newest first.
    pub sessions: Vec<SessionRecord>,
    /// Known games.
    pub games: Vec<GameEntry>,
    /// Privacy table.
    pub privacy: Vec<PrivacyItem>,
    /// Recent logs, oldest first.
    pub logs: Vec<LogLine>,
    /// Error code of the last failed command, for a toast.
    pub last_error: Option<String>,
    /// Increments on every command answer, so the UI can tell answers apart.
    pub answers: u64,
}

/// Commands for the link thread.
#[derive(Debug, Clone)]
pub enum Cmd {
    /// Send a request, then refresh everything.
    Call(Request),
    /// Refresh everything now.
    Refresh,
}

fn fetch_all(
    ch: &mut valkyr_ipc::Channel<Box<dyn valkyr_ipc::endpoint::Duplex>>,
    snap: &mut Snapshot,
) -> bool {
    let mut ok = true;
    let mut call = |r: Request| -> Option<Response> {
        match ch.call::<_, Response>(&r) {
            Ok(x) => Some(x),
            Err(_) => {
                ok = false;
                None
            }
        }
    };
    if let Some(Response::Status(s)) = call(Request::Status) {
        snap.status = Some(*s);
    }
    if let Some(Response::Sessions(s)) = call(Request::Sessions { limit: 50 }) {
        snap.sessions = s;
    }
    if let Some(Response::Games(g)) = call(Request::Games) {
        snap.games = g;
    }
    if let Some(Response::Privacy(p)) = call(Request::Privacy) {
        snap.privacy = p;
    }
    if let Some(Response::Logs(l)) = call(Request::Logs { limit: 200 }) {
        snap.logs = l;
    }
    ok
}

/// Starts the link thread. `publish` is called with every new snapshot.
pub fn spawn<F: Fn(Snapshot) + Send + 'static>(dir: PathBuf, publish: F) -> Sender<Cmd> {
    let (tx, rx) = channel::<Cmd>();
    std::thread::spawn(move || {
        let mut snap = Snapshot::default();
        let mut last_sent: Option<Snapshot> = None;
        let mut emit = |s: &Snapshot| {
            if last_sent.as_ref() != Some(s) {
                publish(s.clone());
                last_sent = Some(s.clone());
            }
        };
        loop {
            let mut ch = match valkyr_ipc::endpoint::connect(
                &dir,
                Role::Companion,
                Duration::from_secs(4),
            ) {
                Ok(c) => c,
                Err(_) => {
                    snap = Snapshot {
                        answers: snap.answers,
                        ..Snapshot::default()
                    };
                    emit(&snap);
                    match rx.recv_timeout(Duration::from_secs(3)) {
                        Err(RecvTimeoutError::Disconnected) => return,
                        _ => continue,
                    }
                }
            };
            snap.connected = true;
            if !fetch_all(&mut ch, &mut snap) {
                continue;
            }
            emit(&snap);
            let mut last_full = Instant::now();
            loop {
                let cmd = match rx.recv_timeout(Duration::from_secs(2)) {
                    Ok(c) => Some(c),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                let ok = match cmd {
                    Some(Cmd::Call(req)) => match ch.call::<_, Response>(&req) {
                        Ok(resp) => {
                            snap.answers += 1;
                            snap.last_error = match resp {
                                Response::Error { code, .. } => Some(code),
                                _ => None,
                            };
                            last_full = Instant::now();
                            fetch_all(&mut ch, &mut snap)
                        }
                        Err(_) => false,
                    },
                    Some(Cmd::Refresh) => {
                        last_full = Instant::now();
                        fetch_all(&mut ch, &mut snap)
                    }
                    None if last_full.elapsed() >= Duration::from_secs(10) => {
                        last_full = Instant::now();
                        fetch_all(&mut ch, &mut snap)
                    }
                    None => match ch.call::<_, Response>(&Request::Status) {
                        Ok(Response::Status(s)) => {
                            snap.status = Some(*s);
                            true
                        }
                        Ok(_) => true,
                        Err(_) => false,
                    },
                };
                if !ok {
                    snap.connected = false;
                    emit(&snap);
                    break;
                }
                emit(&snap);
            }
        }
    });
    tx
}
