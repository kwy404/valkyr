//! Agent state and request handling. Transport free, so it is unit tested
//! directly; [`crate::server`] wraps it in the IPC endpoint.

use crate::privacy;
use crate::sensor::{Output, Sensor};
use crate::store;
use crate::verify::BatchVerifier;
use crate::{now_ms, now_unix, AGENT};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::PathBuf;
use valkyr_ipc::auth::Role;
use valkyr_ipc::proto::{
    AgentState, GameEntry, Issue, KernelView, LogLine, Request, Response, RunningGame,
    SessionRecord, StatusView, UpdateInfo,
};
use valkyr_sensor_proto::access::MAX_TRUSTED;
use valkyr_sensor_proto::command::Session;
use valkyr_tiers::{
    admit, Admission, Consent, SensorAvailability, SensorState, Tier, TierStatement,
};

/// Sessions kept in history.
pub const HISTORY: usize = 200;
/// Log lines kept in memory.
pub const LOG_LINES: usize = 500;

/// Persisted settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Stop every check while no protected game runs.
    pub pause_when_idle: bool,
    /// Tier 3 consent.
    pub consent: Consent,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            pause_when_idle: true,
            consent: Consent::default(),
        }
    }
}

struct Running {
    game: RunningGame,
    verifier: Option<BatchVerifier>,
    armed: bool,
}

/// The agent.
pub struct Agent {
    dir: Option<PathBuf>,
    settings: Settings,
    sessions: Vec<SessionRecord>,
    games: Vec<GameEntry>,
    logs: VecDeque<LogLine>,
    sensor: Box<dyn Sensor>,
    pinned: Option<[u8; 32]>,
    running: Option<Running>,
    update: Option<UpdateInfo>,
    update_manifest: Option<PathBuf>,
    issues: Vec<Issue>,
    own_pid: u32,
    platform: &'static str,
}

fn platform() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

impl Agent {
    /// Creates an agent. With `dir` set, settings, history and logs are
    /// persisted there.
    pub fn new(dir: Option<PathBuf>, sensor: Box<dyn Sensor>, pinned: Option<[u8; 32]>) -> Agent {
        let (settings, sessions, games) = match &dir {
            Some(d) => (
                store::load(&d.join("settings.json")),
                store::load::<Vec<SessionRecord>>(&d.join("sessions.json")),
                store::load::<Vec<GameEntry>>(&d.join("games.json")),
            ),
            None => Default::default(),
        };
        let mut a = Agent {
            dir,
            settings,
            sessions,
            games,
            logs: VecDeque::new(),
            sensor,
            pinned,
            running: None,
            update: None,
            update_manifest: None,
            issues: Vec::new(),
            own_pid: std::process::id(),
            platform: platform(),
        };
        // A session still open in the history means the agent stopped
        // while a game ran; close it now.
        let now = now_unix();
        for s in a.sessions.iter_mut().filter(|s| s.ended_at.is_none()) {
            s.ended_at = Some(now);
        }
        a.log("info", format!("{AGENT} started"));
        a
    }

    /// Sets the update manifest path.
    pub fn set_update_manifest(&mut self, p: Option<PathBuf>) {
        self.update_manifest = p;
    }

    /// Adds a log line.
    pub fn log(&mut self, level: &str, message: impl Into<String>) {
        let line = LogLine {
            time_ms: now_ms(),
            level: level.into(),
            message: message.into(),
        };
        if let Some(d) = &self.dir {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(d.join("agent.log"))
            {
                let _ = writeln!(f, "{} {} {}", line.time_ms, line.level, line.message);
            }
        }
        if self.logs.len() == LOG_LINES {
            self.logs.pop_front();
        }
        self.logs.push_back(line);
    }

    fn persist(&mut self) {
        let Some(d) = self.dir.clone() else { return };
        let r = store::save(&d.join("settings.json"), &self.settings)
            .and_then(|_| store::save(&d.join("sessions.json"), &self.sessions))
            .and_then(|_| store::save(&d.join("games.json"), &self.games));
        if let Err(e) = r {
            self.log("error", format!("could not save state: {e}"));
        }
    }

    fn set_issue(&mut self, code: &str, detail: impl Into<String>) {
        self.issues.retain(|i| i.code != code);
        self.issues.push(Issue {
            code: code.into(),
            detail: detail.into(),
        });
    }

    fn clear_issue(&mut self, code: &str) {
        self.issues.retain(|i| i.code != code);
    }

    /// Current status.
    pub fn status(&mut self) -> StatusView {
        let availability = self.sensor.availability();
        let state = if !self.issues.is_empty() {
            AgentState::Issue
        } else if self.running.is_some() {
            AgentState::Protecting
        } else {
            AgentState::Idle
        };
        StatusView {
            agent: AGENT.into(),
            state,
            pause_when_idle: self.settings.pause_when_idle,
            game: self.running.as_ref().map(|r| r.game.clone()),
            kernel: KernelView {
                consent: self.settings.consent.clone(),
                availability,
                sensor_name: self.sensor.name(),
                platform: self.platform.into(),
            },
            update: self.update.clone(),
            issues: self.issues.clone(),
        }
    }

    /// Handles one request from a peer with `role`.
    pub fn handle(&mut self, role: Role, req: Request) -> Response {
        let game_only = matches!(
            req,
            Request::GameStart { .. } | Request::TierStatement { .. } | Request::GameEnd
        );
        let companion_only = matches!(
            req,
            Request::SetPauseWhenIdle { .. }
                | Request::KernelConsent { .. }
                | Request::CheckUpdates
        );
        if (game_only && role != Role::Game) || (companion_only && role != Role::Companion) {
            return Response::error("forbidden", "this request is not allowed for this client");
        }
        match req {
            Request::Status => Response::Status(Box::new(self.status())),
            Request::Sessions { limit } => Response::Sessions(
                self.sessions
                    .iter()
                    .rev()
                    .take(limit.min(HISTORY))
                    .cloned()
                    .collect(),
            ),
            Request::Games => Response::Games(self.games.clone()),
            Request::Privacy => {
                let tier2 = self
                    .running
                    .as_ref()
                    .is_some_and(|r| r.game.tier >= Tier::ClientUser);
                let kernel = self.running.as_ref().is_some_and(|r| r.armed);
                Response::Privacy(privacy::table(tier2, kernel))
            }
            Request::Logs { limit } => {
                let n = limit.min(LOG_LINES);
                Response::Logs(self.logs.iter().rev().take(n).rev().cloned().collect())
            }
            Request::SetPauseWhenIdle { enabled } => {
                self.settings.pause_when_idle = enabled;
                self.log("info", format!("pause when idle set to {enabled}"));
                self.persist();
                Response::Ok
            }
            Request::KernelConsent { accept, language } => self.consent(accept, &language),
            Request::CheckUpdates => self.check_updates(),
            Request::GameStart {
                policy,
                pid,
                has_client,
            } => self.game_start(policy, pid, has_client),
            Request::TierStatement {
                session_id,
                counter,
            } => self.statement(session_id, counter),
            Request::GameEnd => {
                self.game_end();
                Response::Ok
            }
        }
    }

    fn consent(&mut self, accept: bool, language: &str) -> Response {
        if accept {
            if let SensorAvailability::Unsupported(r) = self.sensor.availability() {
                return Response::error("sensor_unsupported", r);
            }
            self.settings.consent = Consent::accept(now_unix(), language);
            self.persist();
            self.log("info", "the player accepted the kernel sensor");
            match self.sensor.install() {
                Ok(()) => {
                    self.clear_issue("sensor_install_failed");
                    self.log("info", format!("installed {}", self.sensor.name()));
                    Response::Ok
                }
                Err(e) => {
                    self.set_issue("sensor_install_failed", e.clone());
                    self.log("error", format!("sensor install failed: {e}"));
                    Response::error("sensor_install_failed", e)
                }
            }
        } else {
            if self.running.as_ref().is_some_and(|r| r.armed) {
                let _ = self.sensor.disarm();
                if let Some(r) = self.running.as_mut() {
                    r.armed = false;
                    r.game.sensor = SensorState::Off;
                }
            }
            self.settings.consent.revoke();
            self.persist();
            self.log("info", "the player withdrew consent for the kernel sensor");
            let r = self.sensor.uninstall();
            self.issues.retain(|i| !i.code.starts_with("sensor_"));
            match r {
                Ok(()) => {
                    self.log("info", "kernel sensor removed");
                    Response::Ok
                }
                Err(e) => {
                    self.set_issue("sensor_uninstall_failed", e.clone());
                    Response::error("sensor_uninstall_failed", e)
                }
            }
        }
    }

    fn check_updates(&mut self) -> Response {
        #[derive(Deserialize)]
        struct Manifest {
            version: String,
            notes_url: String,
        }
        let Some(p) = self.update_manifest.clone() else {
            self.update = None;
            return Response::Ok;
        };
        match std::fs::read(&p)
            .ok()
            .and_then(|b| serde_json::from_slice::<Manifest>(&b).ok())
        {
            Some(m) if newer(&m.version, env!("CARGO_PKG_VERSION")) => {
                self.log("info", format!("update {} available", m.version));
                self.update = Some(UpdateInfo {
                    version: m.version,
                    notes_url: m.notes_url,
                });
            }
            _ => self.update = None,
        }
        Response::Ok
    }

    fn game_start(
        &mut self,
        policy: valkyr_tiers::GamePolicy,
        pid: u32,
        has_client: bool,
    ) -> Response {
        if let Err(e) = policy.validate() {
            return Response::error("bad_policy", e.0);
        }
        if pid == 0 {
            return Response::error("bad_pid", "process id 0");
        }
        if self.running.is_some() {
            self.game_end();
        }
        let now = now_unix();
        match self.games.iter_mut().find(|g| g.policy.id == policy.id) {
            Some(g) => {
                g.policy = policy.clone();
                g.last_played = Some(now);
            }
            None => self.games.push(GameEntry {
                policy: policy.clone(),
                last_played: Some(now),
            }),
        }
        let availability = self.sensor.availability();
        let mut admission = admit(&policy, has_client, &self.settings.consent, &availability);
        let mut verifier = None;
        let mut armed = false;
        if let Admission::Start {
            tier,
            arm_kernel: true,
        } = admission.clone()
        {
            let session = match random_session() {
                Ok(s) => s,
                Err(e) => return Response::error("rng", e),
            };
            let mut trusted = [0u32; MAX_TRUSTED];
            trusted[0] = self.own_pid;
            match self.sensor.arm(pid, trusted, session) {
                Ok(()) => {
                    armed = true;
                    verifier = Some(BatchVerifier::new(self.pinned, session));
                    self.clear_issue("sensor_failed");
                    self.log("info", format!("kernel sensor armed for {}", policy.name));
                    admission = Admission::Start {
                        tier,
                        arm_kernel: true,
                    };
                }
                Err(e) => {
                    self.set_issue("sensor_failed", e.clone());
                    self.log("error", format!("kernel sensor failed to start: {e}"));
                    admission = if policy.kernel == valkyr_tiers::KernelMode::Required {
                        Admission::SensorProblem { reason: e }
                    } else {
                        let base = if has_client {
                            Tier::ClientUser
                        } else {
                            Tier::Server
                        };
                        Admission::Start {
                            tier: base,
                            arm_kernel: false,
                        }
                    };
                }
            }
        }
        if let Admission::Start { tier, .. } = admission {
            let game = RunningGame {
                id: policy.id.clone(),
                name: policy.name.clone(),
                pid,
                started_at: now,
                tier,
                sensor: if armed {
                    SensorState::Armed
                } else {
                    SensorState::Off
                },
                heartbeats: 0,
            };
            self.sessions.push(SessionRecord {
                game: policy.id.clone(),
                name: policy.name.clone(),
                started_at: now,
                ended_at: None,
                tier,
                heartbeats: 0,
                kernel: None,
            });
            if self.sessions.len() > HISTORY {
                let extra = self.sessions.len() - HISTORY;
                self.sessions.drain(..extra);
            }
            self.running = Some(Running {
                game,
                verifier,
                armed,
            });
            self.log(
                "info",
                format!("protecting {} at tier {}", policy.name, tier as u8),
            );
        } else {
            self.log(
                "warn",
                format!("{} cannot start: {admission:?}", policy.name),
            );
        }
        self.persist();
        Response::Admission(admission)
    }

    /// Drains the sensor into the verifier. Called on every statement and
    /// periodically by the server so the sensor ring never fills up.
    pub fn tick(&mut self) {
        let Some(r) = self.running.as_mut() else {
            return;
        };
        if !r.armed {
            return;
        }
        let outs: Result<Vec<Output>, String> = self.sensor.poll();
        let mut errors = Vec::new();
        match outs {
            Ok(outs) => {
                if let Some(v) = r.verifier.as_mut() {
                    for o in &outs {
                        if let Err(e) = v.absorb(o) {
                            errors.push(e);
                        }
                    }
                }
            }
            Err(e) => errors.push(e),
        }
        let healthy = r.verifier.as_ref().is_some_and(|v| v.healthy());
        r.game.sensor = if healthy && errors.is_empty() {
            SensorState::Armed
        } else {
            SensorState::Unavailable
        };
        for e in errors {
            self.set_issue("sensor_failed", e.clone());
            self.log("error", e);
        }
    }

    fn statement(&mut self, session_id: String, counter: u64) -> Response {
        self.tick();
        let Some(r) = self.running.as_mut() else {
            return Response::error("no_game", "no protected game is running");
        };
        r.game.heartbeats += 1;
        let kernel = if r.game.sensor == SensorState::Armed {
            r.verifier.as_ref().map(|v| v.summary)
        } else {
            None
        };
        let st = TierStatement {
            game: r.game.id.clone(),
            session_id,
            heartbeat_counter: counter,
            tier: if r.game.sensor == SensorState::Armed {
                Tier::Kernel
            } else {
                r.game.tier.min(Tier::ClientUser)
            },
            sensor: if r.armed {
                r.game.sensor
            } else {
                SensorState::Off
            },
            kernel,
        };
        if let Some(s) = self.sessions.last_mut() {
            s.heartbeats = r.game.heartbeats;
            s.kernel = r.verifier.as_ref().map(|v| v.summary);
        }
        Response::Statement(st)
    }

    /// Ends the running game: disarms and stops the sensor and closes the
    /// session record. Also called when a game connection drops.
    pub fn game_end(&mut self) {
        self.tick();
        let Some(r) = self.running.take() else { return };
        if r.armed {
            if let Err(e) = self.sensor.disarm() {
                self.log("error", format!("sensor stop failed: {e}"));
            }
        }
        if let Some(s) = self.sessions.last_mut() {
            if s.ended_at.is_none() {
                s.ended_at = Some(now_unix());
                s.heartbeats = r.game.heartbeats;
                s.kernel = r.verifier.as_ref().map(|v| v.summary);
            }
        }
        self.clear_issue("sensor_failed");
        self.log("info", format!("{} ended, protection stopped", r.game.name));
        self.persist();
    }

    /// Recent sensor records of the running game (local only).
    pub fn recent_records(&self) -> usize {
        self.running
            .as_ref()
            .and_then(|r| r.verifier.as_ref())
            .map_or(0, |v| v.recent.len())
    }

    /// Inserts sample history (demo mode only).
    pub fn seed_demo(&mut self, sessions: Vec<SessionRecord>, games: Vec<GameEntry>) {
        self.sessions = sessions;
        self.games = games;
    }
}

fn random_session() -> Result<Session, String> {
    let mut b = [0u8; 48];
    getrandom::getrandom(&mut b).map_err(|e| e.to_string())?;
    let mut nonce = [0u8; 16];
    let mut salt = [0u8; 32];
    nonce.copy_from_slice(&b[..16]);
    salt.copy_from_slice(&b[16..]);
    if nonce == [0; 16] {
        nonce[0] = 1;
    }
    Ok(Session { nonce, salt })
}

/// Numeric dotted version comparison (`0.10.0` is newer than `0.9.3`).
pub fn newer(candidate: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> { s.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    let (a, b) = (parse(candidate), parse(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        if x != y {
            return x > y;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensor::sim::{Injector, SimSensor};
    use valkyr_driver_identity::{dev_seed, public_key_of};
    use valkyr_sensor_proto::event::{Event, EventKind};
    use valkyr_tiers::{GamePolicy, KernelMode};

    fn agent(installed: bool) -> (Agent, Injector) {
        let (s, inj) = SimSensor::new(dev_seed(), installed);
        (
            Agent::new(None, Box::new(s), Some(public_key_of(&dev_seed()))),
            inj,
        )
    }

    fn policy(kernel: KernelMode) -> GamePolicy {
        GamePolicy {
            kernel,
            ..GamePolicy::new("arena", "Arena")
        }
    }

    fn start(a: &mut Agent, kernel: KernelMode) -> Admission {
        match a.handle(
            Role::Game,
            Request::GameStart {
                policy: policy(kernel),
                pid: 4242,
                has_client: true,
            },
        ) {
            Response::Admission(x) => x,
            other => panic!("{other:?}"),
        }
    }

    fn statement(a: &mut Agent, counter: u64) -> TierStatement {
        match a.handle(
            Role::Game,
            Request::TierStatement {
                session_id: "s".into(),
                counter,
            },
        ) {
            Response::Statement(s) => s,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn roles_are_enforced() {
        let (mut a, _) = agent(false);
        assert!(matches!(
            a.handle(Role::Companion, Request::GameEnd),
            Response::Error { .. }
        ));
        assert!(matches!(
            a.handle(
                Role::Game,
                Request::KernelConsent {
                    accept: true,
                    language: "en".into()
                }
            ),
            Response::Error { .. }
        ));
        assert!(matches!(
            a.handle(Role::Game, Request::Status),
            Response::Status(_)
        ));
    }

    #[test]
    fn full_tier3_flow() {
        let (mut a, inj) = agent(false);
        assert_eq!(start(&mut a, KernelMode::Required), Admission::NeedsConsent);
        assert_eq!(a.status().state, AgentState::Idle);
        assert_eq!(
            a.handle(
                Role::Companion,
                Request::KernelConsent {
                    accept: true,
                    language: "pt".into()
                }
            ),
            Response::Ok
        );
        assert_eq!(
            start(&mut a, KernelMode::Required),
            Admission::Start {
                tier: Tier::Kernel,
                arm_kernel: true
            }
        );
        assert_eq!(a.status().state, AgentState::Protecting);
        inj.lock()
            .unwrap()
            .push(Event::new(EventKind::HandleStripped, 1, 4242, 7));
        let st = statement(&mut a, 1);
        assert_eq!(st.tier, Tier::Kernel);
        assert_eq!(st.sensor, SensorState::Armed);
        assert_eq!(st.kernel.unwrap().handles_stripped, 1);
        assert!(a.recent_records() >= 2);
        a.handle(Role::Game, Request::GameEnd);
        assert_eq!(a.status().state, AgentState::Idle);
        let Response::Sessions(s) = a.handle(Role::Companion, Request::Sessions { limit: 5 })
        else {
            panic!()
        };
        assert_eq!(s.len(), 1);
        assert!(s[0].ended_at.is_some());
        assert_eq!(s[0].kernel.unwrap().handles_stripped, 1);
        assert_eq!(
            a.handle(
                Role::Companion,
                Request::KernelConsent {
                    accept: false,
                    language: "pt".into()
                }
            ),
            Response::Ok
        );
        assert!(!a.status().kernel.consent.is_valid());
        assert_eq!(
            a.status().kernel.availability,
            SensorAvailability::NotInstalled
        );
    }

    #[test]
    fn wrong_key_marks_sensor_unavailable() {
        let (s, _) = SimSensor::new([9; 32], true);
        let mut a = Agent::new(None, Box::new(s), Some(public_key_of(&dev_seed())));
        a.handle(
            Role::Companion,
            Request::KernelConsent {
                accept: true,
                language: "en".into(),
            },
        );
        start(&mut a, KernelMode::Optional);
        let st = statement(&mut a, 1);
        assert_eq!(st.sensor, SensorState::Unavailable);
        assert!(st.kernel.is_none());
        assert_eq!(st.tier, Tier::ClientUser);
        assert_eq!(a.status().state, AgentState::Issue);
    }

    #[test]
    fn kernel_off_games_never_arm() {
        let (mut a, _) = agent(true);
        a.handle(
            Role::Companion,
            Request::KernelConsent {
                accept: true,
                language: "en".into(),
            },
        );
        assert_eq!(
            start(&mut a, KernelMode::Off),
            Admission::Start {
                tier: Tier::ClientUser,
                arm_kernel: false
            }
        );
        let st = statement(&mut a, 1);
        assert_eq!(st.sensor, SensorState::Off);
        let Response::Privacy(p) = a.handle(Role::Companion, Request::Privacy) else {
            panic!()
        };
        assert!(p
            .iter()
            .any(|r| r.key == "heartbeat.build_hash" && r.active));
        assert!(p
            .iter()
            .all(|r| !(r.key.starts_with("kernel.") && r.active)));
    }

    #[test]
    fn withdrawing_consent_mid_game_disarms() {
        let (mut a, _) = agent(true);
        a.handle(
            Role::Companion,
            Request::KernelConsent {
                accept: true,
                language: "en".into(),
            },
        );
        start(&mut a, KernelMode::Optional);
        a.handle(
            Role::Companion,
            Request::KernelConsent {
                accept: false,
                language: "en".into(),
            },
        );
        let st = statement(&mut a, 1);
        assert_eq!(st.sensor, SensorState::Off);
    }

    #[test]
    fn settings_and_logs() {
        let (mut a, _) = agent(false);
        assert!(a.status().pause_when_idle);
        a.handle(
            Role::Companion,
            Request::SetPauseWhenIdle { enabled: false },
        );
        assert!(!a.status().pause_when_idle);
        let Response::Logs(l) = a.handle(Role::Companion, Request::Logs { limit: 1 }) else {
            panic!()
        };
        assert_eq!(l.len(), 1);
        assert!(l[0].message.contains("pause when idle"));
        assert!(matches!(
            a.handle(
                Role::Game,
                Request::TierStatement {
                    session_id: "s".into(),
                    counter: 1
                }
            ),
            Response::Error { .. }
        ));
    }

    #[test]
    fn persistence_roundtrip_closes_open_sessions() {
        let dir = std::env::temp_dir().join(format!("valkyr-agent-{}", std::process::id()));
        {
            let (s, _) = SimSensor::new(dev_seed(), false);
            let mut a = Agent::new(Some(dir.clone()), Box::new(s), None);
            start(&mut a, KernelMode::Off);
        }
        let (s, _) = SimSensor::new(dev_seed(), false);
        let mut a = Agent::new(Some(dir.clone()), Box::new(s), None);
        let Response::Sessions(s) = a.handle(Role::Companion, Request::Sessions { limit: 5 })
        else {
            panic!()
        };
        assert_eq!(s.len(), 1);
        assert!(s[0].ended_at.is_some());
        let Response::Games(g) = a.handle(Role::Companion, Request::Games) else {
            panic!()
        };
        assert_eq!(g[0].policy.id, "arena");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn updates_from_manifest() {
        let dir = std::env::temp_dir().join(format!("valkyr-upd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("u.json");
        std::fs::write(
            &p,
            r#"{"version":"99.0.0","notes_url":"https://example.invalid/notes"}"#,
        )
        .unwrap();
        let (mut a, _) = agent(false);
        a.set_update_manifest(Some(p));
        a.handle(Role::Companion, Request::CheckUpdates);
        assert_eq!(a.status().update.unwrap().version, "99.0.0");
        std::fs::remove_dir_all(dir).unwrap();
        assert!(newer("0.10.0", "0.9.3"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.0.9", "0.1"));
    }
}
