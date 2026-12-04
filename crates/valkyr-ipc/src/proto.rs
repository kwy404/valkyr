//! Messages between the agent, the companion app and games.
//!
//! Everything here is what the companion app can show. None of it leaves
//! the machine: the only data sent to a game server is the heartbeat of
//! `valkyr-client` and the [`valkyr_tiers::TierStatement`] next to it.

use serde::{Deserialize, Serialize};
use valkyr_tiers::{
    Admission, Consent, GamePolicy, KernelSummary, SensorAvailability, SensorState, Tier,
};

/// Overall state, drives the tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    /// No protected game is running; nothing is collected.
    Idle,
    /// A protected game is running.
    Protecting,
    /// Something needs the player's attention (see `issues`).
    Issue,
}

/// A game that is running now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningGame {
    /// Game id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Process id.
    pub pid: u32,
    /// Unix seconds.
    pub started_at: u64,
    /// Highest tier running.
    pub tier: Tier,
    /// Tier 3 sensor state.
    pub sensor: SensorState,
    /// Heartbeats answered this session.
    pub heartbeats: u64,
}

/// Tier 3 state for the dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KernelView {
    /// The player's consent.
    pub consent: Consent,
    /// Can the sensor run.
    pub availability: SensorAvailability,
    /// Display name of the sensor (studio specific on Windows).
    pub sensor_name: String,
    /// `windows`, `linux` or `macos`.
    pub platform: String,
}

/// An available update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateInfo {
    /// New version.
    pub version: String,
    /// Release notes page.
    pub notes_url: String,
}

/// Something the player should look at. `code` is a stable key the app
/// translates; `detail` is an optional untranslated technical hint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    /// Stable key, for example `sensor_failed`.
    pub code: String,
    /// Technical detail.
    pub detail: String,
}

/// Agent status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusView {
    /// Agent name and version.
    pub agent: String,
    /// Overall state.
    pub state: AgentState,
    /// Stop every check while no protected game runs.
    pub pause_when_idle: bool,
    /// The running game.
    pub game: Option<RunningGame>,
    /// Tier 3.
    pub kernel: KernelView,
    /// Pending update.
    pub update: Option<UpdateInfo>,
    /// Open issues.
    pub issues: Vec<Issue>,
}

/// One finished or running session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRecord {
    /// Game id.
    pub game: String,
    /// Display name.
    pub name: String,
    /// Unix seconds.
    pub started_at: u64,
    /// Unix seconds, `None` while running.
    pub ended_at: Option<u64>,
    /// Highest tier that ran.
    pub tier: Tier,
    /// Heartbeats answered.
    pub heartbeats: u64,
    /// Sensor counters, when tier 3 ran.
    pub kernel: Option<KernelSummary>,
}

/// A game known to the agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameEntry {
    /// Operator policy as last received from the game server.
    pub policy: GamePolicy,
    /// Unix seconds, `None` if never played.
    pub last_played: Option<u64>,
}

/// One row of the privacy page: a data item, the tier it belongs to and
/// whether it is collected on this machine right now. The app shows the
/// translated text for `key`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivacyItem {
    /// Stable key, for example `heartbeat.build_hash`.
    pub key: String,
    /// Tier the item belongs to.
    pub tier: Tier,
    /// Leaves the machine (inside a heartbeat or tier statement).
    pub sent: bool,
    /// Collected at all with the current settings.
    pub active: bool,
}

/// Log line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogLine {
    /// Unix milliseconds.
    pub time_ms: u64,
    /// `info`, `warn` or `error`.
    pub level: String,
    /// Message.
    pub message: String,
}

/// Requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    /// Current status.
    Status,
    /// Most recent sessions, newest first.
    Sessions {
        /// Maximum number.
        limit: usize,
    },
    /// Known games.
    Games,
    /// Privacy table.
    Privacy,
    /// Most recent log lines.
    Logs {
        /// Maximum number.
        limit: usize,
    },
    /// Changes the idle pause setting.
    SetPauseWhenIdle {
        /// New value.
        enabled: bool,
    },
    /// Accepts (installs the sensor) or withdraws (stops and uninstalls
    /// it) the tier 3 consent.
    KernelConsent {
        /// Accept or withdraw.
        accept: bool,
        /// Language the consent text was shown in.
        language: String,
    },
    /// Asks the agent to look for an update now.
    CheckUpdates,
    /// Game: a protected game starts.
    GameStart {
        /// Policy the game server sent for this game.
        policy: GamePolicy,
        /// Game process id.
        pid: u32,
        /// The game uses `valkyr-client`.
        has_client: bool,
    },
    /// Game: build the tier statement for a heartbeat.
    TierStatement {
        /// Heartbeat session.
        session_id: String,
        /// Heartbeat counter.
        counter: u64,
    },
    /// Game: the game is exiting.
    GameEnd,
}

/// Responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum Response {
    /// Status.
    Status(Box<StatusView>),
    /// Sessions.
    Sessions(Vec<SessionRecord>),
    /// Games.
    Games(Vec<GameEntry>),
    /// Privacy table.
    Privacy(Vec<PrivacyItem>),
    /// Logs.
    Logs(Vec<LogLine>),
    /// Admission for `GameStart`.
    Admission(Admission),
    /// Statement for `TierStatement`.
    Statement(valkyr_tiers::TierStatement),
    /// Done.
    Ok,
    /// Refused or failed.
    Error {
        /// Stable key.
        code: String,
        /// Detail.
        message: String,
    },
}

impl Response {
    /// Builds an error response.
    pub fn error(code: &str, message: impl Into<String>) -> Response {
        Response::Error {
            code: code.into(),
            message: message.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_have_readable_json() {
        let r = Request::KernelConsent {
            accept: true,
            language: "ja".into(),
        };
        let j = serde_json::to_string(&r).unwrap();
        assert_eq!(
            j,
            r#"{"op":"kernel_consent","accept":true,"language":"ja"}"#
        );
        assert_eq!(serde_json::from_str::<Request>(&j).unwrap(), r);
        assert_eq!(
            serde_json::to_string(&Request::Status).unwrap(),
            r#"{"op":"status"}"#
        );
        assert!(serde_json::from_str::<Request>(r#"{"op":"format_disk"}"#).is_err());
    }

    #[test]
    fn responses_roundtrip() {
        let r = Response::error("denied", "no");
        let j = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<Response>(&j).unwrap(), r);
        assert_eq!(
            serde_json::to_string(&Response::Ok).unwrap(),
            r#"{"kind":"ok"}"#
        );
    }
}
