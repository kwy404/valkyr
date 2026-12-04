//! Tray icon frames (rasterized by `build.rs`), state selection and the
//! small animation scheduler.

use crate::link::Snapshot;
use std::time::{Duration, Instant};
use valkyr_ipc::proto::AgentState;

/// One rasterized frame.
#[derive(Debug)]
pub struct Frame {
    /// State key.
    pub state: &'static str,
    /// Frame index.
    pub frame: u8,
    /// Width and height in pixels.
    pub size: u32,
    /// Straight RGBA.
    pub rgba: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

/// What the tray icon shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayState {
    /// Healthy, no game.
    Protected,
    /// A protected game is running.
    Game,
    /// An update is waiting.
    Update,
    /// Needs attention.
    Issue,
    /// The agent is not reachable.
    Offline,
}

impl TrayState {
    /// Key used in the frame table.
    pub fn key(self) -> &'static str {
        match self {
            TrayState::Protected => "protected",
            TrayState::Game => "game",
            TrayState::Update => "update",
            TrayState::Issue => "issue",
            TrayState::Offline => "offline",
        }
    }

    /// Number of animation frames.
    pub fn frames(self) -> u8 {
        FRAMES
            .iter()
            .filter(|f| f.state == self.key() && f.size == FRAMES[0].size)
            .count() as u8
    }

    /// Frame period and the rest between two animation cycles.
    fn timing(self) -> Option<(Duration, Duration)> {
        match self {
            TrayState::Game => Some((Duration::from_millis(70), Duration::from_secs(15))),
            TrayState::Issue => Some((Duration::from_millis(90), Duration::from_secs(4))),
            _ => None,
        }
    }
}

/// Chooses the state from a snapshot. Issues win over a running game,
/// which wins over an update.
pub fn state_of(s: &Snapshot) -> TrayState {
    let Some(st) = s.status.as_ref().filter(|_| s.connected) else {
        return TrayState::Offline;
    };
    if st.state == AgentState::Issue {
        TrayState::Issue
    } else if st.game.is_some() {
        TrayState::Game
    } else if st.update.is_some() {
        TrayState::Update
    } else {
        TrayState::Protected
    }
}

/// All rasterized sizes, ascending.
pub fn sizes() -> Vec<u32> {
    let mut v: Vec<u32> = FRAMES.iter().map(|f| f.size).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Picks the frame size for a display scale factor.
pub fn pick_size(scale: f64) -> u32 {
    let base = if cfg!(windows) {
        16.0
    } else if cfg!(target_os = "macos") {
        18.0
    } else {
        22.0
    };
    let want = (base * scale.clamp(1.0, 4.0)).round() as u32;
    let all = sizes();
    all.iter()
        .copied()
        .find(|&s| s >= want)
        .unwrap_or_else(|| *all.last().expect("at least one icon size"))
}

/// Looks a frame up.
pub fn frame(state: TrayState, index: u8, size: u32) -> &'static Frame {
    FRAMES
        .iter()
        .find(|f| f.state == state.key() && f.frame == index && f.size == size)
        .or_else(|| {
            FRAMES
                .iter()
                .find(|f| f.state == state.key() && f.size == size)
        })
        .expect("every state has a frame at every size")
}

/// Builds a tray icon.
pub fn tray_icon(state: TrayState, index: u8, size: u32) -> tray_icon::Icon {
    let f = frame(state, index, size);
    tray_icon::Icon::from_rgba(f.rgba.to_vec(), f.size, f.size).expect("valid rgba frame")
}

/// Decides which frame to show and when to wake up next.
#[derive(Debug, Clone)]
pub struct Animator {
    state: TrayState,
    frame: u8,
    next: Option<Instant>,
}

impl Animator {
    /// Starts in `state`, showing its rest frame.
    pub fn new(state: TrayState, now: Instant) -> Self {
        let mut a = Animator {
            state,
            frame: 0,
            next: None,
        };
        a.start_cycle(now);
        a
    }

    fn start_cycle(&mut self, now: Instant) {
        self.frame = 0;
        self.next = self.state.timing().map(|(step, _)| now + step);
    }

    /// Current state.
    pub fn state(&self) -> TrayState {
        self.state
    }

    /// Current frame.
    pub fn frame(&self) -> u8 {
        self.frame
    }

    /// Switches state; returns `true` when the icon must change.
    pub fn set_state(&mut self, state: TrayState, now: Instant) -> bool {
        if state == self.state {
            return false;
        }
        self.state = state;
        self.start_cycle(now);
        true
    }

    /// Next wake up, if animating.
    pub fn deadline(&self) -> Option<Instant> {
        self.next
    }

    /// Advances if the deadline passed; returns `true` when the frame
    /// changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        let (Some(next), Some((step, rest))) = (self.next, self.state.timing()) else {
            return false;
        };
        if now < next {
            return false;
        }
        let frames = self.state.frames().max(1);
        let before = self.frame;
        if self.frame + 1 < frames {
            self.frame += 1;
            self.next = Some(now + step);
        } else {
            self.frame = 0;
            self.next = Some(now + rest);
        }
        before != self.frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use valkyr_ipc::proto::{KernelView, RunningGame, StatusView};
    use valkyr_tiers::{Consent, SensorAvailability, SensorState, Tier};

    fn status(state: AgentState, game: bool, update: bool) -> Snapshot {
        Snapshot {
            connected: true,
            status: Some(StatusView {
                agent: "a".into(),
                state,
                pause_when_idle: true,
                game: game.then(|| RunningGame {
                    id: "g".into(),
                    name: "G".into(),
                    pid: 1,
                    started_at: 0,
                    tier: Tier::ClientUser,
                    sensor: SensorState::Off,
                    heartbeats: 0,
                }),
                kernel: KernelView {
                    consent: Consent::default(),
                    availability: SensorAvailability::NotInstalled,
                    sensor_name: "s".into(),
                    platform: "windows".into(),
                },
                update: update.then(|| valkyr_ipc::proto::UpdateInfo {
                    version: "9".into(),
                    notes_url: String::new(),
                }),
                issues: vec![],
            }),
            ..Snapshot::default()
        }
    }

    #[test]
    fn every_state_has_every_size() {
        for st in [
            TrayState::Protected,
            TrayState::Game,
            TrayState::Update,
            TrayState::Issue,
            TrayState::Offline,
        ] {
            for s in sizes() {
                let f = frame(st, 0, s);
                assert_eq!(f.rgba.len(), (s * s * 4) as usize);
                assert!(f.rgba.chunks(4).any(|p| p[3] > 0), "{st:?} {s} is empty");
            }
        }
        assert_eq!(TrayState::Game.frames(), 12);
        assert_eq!(TrayState::Issue.frames(), 8);
        assert_eq!(APP_ICON.len(), 128 * 128 * 4);
    }

    #[test]
    fn animated_frames_differ() {
        let s = *sizes().last().unwrap();
        assert_ne!(
            frame(TrayState::Game, 0, s).rgba,
            frame(TrayState::Game, 6, s).rgba
        );
    }

    #[test]
    fn state_priority() {
        assert_eq!(state_of(&Snapshot::default()), TrayState::Offline);
        assert_eq!(
            state_of(&status(AgentState::Idle, false, false)),
            TrayState::Protected
        );
        assert_eq!(
            state_of(&status(AgentState::Idle, false, true)),
            TrayState::Update
        );
        assert_eq!(
            state_of(&status(AgentState::Protecting, true, true)),
            TrayState::Game
        );
        assert_eq!(
            state_of(&status(AgentState::Issue, true, true)),
            TrayState::Issue
        );
    }

    #[test]
    fn size_choice() {
        let all = sizes();
        assert_eq!(pick_size(1.0), all[0]);
        assert!(pick_size(2.0) >= pick_size(1.0));
        assert_eq!(pick_size(100.0), *all.last().unwrap());
    }

    #[test]
    fn animator_runs_a_cycle_then_rests() {
        let t0 = Instant::now();
        let mut a = Animator::new(TrayState::Protected, t0);
        assert!(a.deadline().is_none());
        assert!(!a.tick(t0 + Duration::from_secs(1)));
        assert!(a.set_state(TrayState::Game, t0));
        assert!(!a.set_state(TrayState::Game, t0));
        for i in 1..12 {
            let now = a.deadline().unwrap();
            assert!(a.tick(now));
            assert_eq!(a.frame(), i);
        }
        let now = a.deadline().unwrap();
        assert!(a.tick(now));
        assert_eq!(a.frame(), 0);
        assert!(a.deadline().unwrap() - now >= Duration::from_secs(10));
        assert!(!a.tick(now + Duration::from_millis(100)));
    }
}
