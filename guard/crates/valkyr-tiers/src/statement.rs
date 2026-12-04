//! What the client tells the server about its tiers.
//!
//! A [`TierStatement`] travels next to a heartbeat and names that
//! heartbeat (session id and counter), so the server only accepts it
//! together with a heartbeat it already verified with the session key.
//! It never carries names, paths or process lists: the kernel part is a
//! [`KernelSummary`] of counters built by the agent from batches it
//! verified against the pinned sensor key.

use crate::policy::Tier;
use serde::{Deserialize, Serialize};
use valkyr_sensor_proto::batch::{BatchHeader, Record};
use valkyr_sensor_proto::event::EventKind;
use valkyr_sensor_proto::image::ImageVerdict;

/// State of the tier 3 sensor for the current game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SensorState {
    /// Not used for this game (policy off or player did not opt in).
    #[default]
    Off,
    /// Armed for the game and delivering verified batches.
    Armed,
    /// Should be armed but is not answering or its batches fail to verify.
    Unavailable,
}

/// Counters from verified sensor batches, cumulative for the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct KernelSummary {
    /// Opens of the game whose memory or thread rights were stripped.
    pub handles_stripped: u32,
    /// Threads created inside the game by another process.
    pub remote_threads: u32,
    /// Unsigned kernel drivers loaded while the game ran.
    pub unsigned_drivers: u32,
    /// Known vulnerable drivers loaded while the game ran.
    pub known_bad_drivers: u32,
    /// Linux and macOS: debugger or memory access attempts that were
    /// blocked.
    pub access_blocked: u32,
    /// Linux and macOS: attempts that were seen but could not be blocked
    /// (report only mode).
    pub access_observed: u32,
    /// Events the sensor dropped because its ring was full.
    pub dropped: u32,
    /// Verified batches.
    pub batches: u64,
    /// Highest verified batch sequence number.
    pub last_seq: u64,
}

impl KernelSummary {
    /// Counts one verified record.
    pub fn absorb(&mut self, r: &Record) {
        let inc = |v: &mut u32| *v = v.saturating_add(1);
        match r.kind {
            EventKind::HandleStripped => inc(&mut self.handles_stripped),
            EventKind::RemoteThread => inc(&mut self.remote_threads),
            EventKind::DriverLoad => {
                if r.detail == ImageVerdict::Unsigned as u8
                    || r.detail == ImageVerdict::UnsignedKnownBad as u8
                {
                    inc(&mut self.unsigned_drivers);
                }
                if r.detail == ImageVerdict::KnownBad as u8
                    || r.detail == ImageVerdict::UnsignedKnownBad as u8
                {
                    inc(&mut self.known_bad_drivers);
                }
            }
            EventKind::PtraceAttach
            | EventKind::VmRead
            | EventKind::VmWrite
            | EventKind::TaskPort => {
                if r.detail == 1 {
                    inc(&mut self.access_blocked)
                } else {
                    inc(&mut self.access_observed)
                }
            }
            EventKind::Armed | EventKind::Disarmed | EventKind::GameExited => {}
        }
    }

    /// Accounts for one verified batch header. Returns `false` (and
    /// changes nothing) when the sequence number does not increase, which
    /// means a replayed or reordered batch.
    pub fn absorb_header(&mut self, h: &BatchHeader) -> bool {
        if h.seq <= self.last_seq {
            return false;
        }
        self.last_seq = h.seq;
        self.batches += 1;
        self.dropped = self.dropped.saturating_add(h.dropped);
        true
    }

    /// Element wise difference against an earlier summary of the same
    /// session (saturating, so a reset reads as zero, not as a wrap).
    pub fn since(&self, earlier: &KernelSummary) -> KernelSummary {
        KernelSummary {
            handles_stripped: self
                .handles_stripped
                .saturating_sub(earlier.handles_stripped),
            remote_threads: self.remote_threads.saturating_sub(earlier.remote_threads),
            unsigned_drivers: self
                .unsigned_drivers
                .saturating_sub(earlier.unsigned_drivers),
            known_bad_drivers: self
                .known_bad_drivers
                .saturating_sub(earlier.known_bad_drivers),
            access_blocked: self.access_blocked.saturating_sub(earlier.access_blocked),
            access_observed: self.access_observed.saturating_sub(earlier.access_observed),
            dropped: self.dropped.saturating_sub(earlier.dropped),
            batches: self.batches.saturating_sub(earlier.batches),
            last_seq: self.last_seq,
        }
    }
}

/// Tier statement sent next to a heartbeat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TierStatement {
    /// Game id from the policy.
    pub game: String,
    /// Session id of the heartbeat this statement goes with.
    pub session_id: String,
    /// Counter of that heartbeat.
    pub heartbeat_counter: u64,
    /// Highest tier running.
    pub tier: Tier,
    /// Tier 3 sensor state.
    pub sensor: SensorState,
    /// Present when the sensor is armed.
    pub kernel: Option<KernelSummary>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(kind: EventKind, detail: u8) -> Record {
        Record {
            kind,
            detail,
            time: 0,
            target_pid: 1,
            actor_pid: 2,
            desired: 0,
            stripped: 0,
            name_hash: [0; 32],
        }
    }

    #[test]
    fn counts_each_kind() {
        let mut s = KernelSummary::default();
        s.absorb(&rec(EventKind::HandleStripped, 0));
        s.absorb(&rec(EventKind::RemoteThread, 0));
        s.absorb(&rec(
            EventKind::DriverLoad,
            ImageVerdict::UnsignedKnownBad as u8,
        ));
        s.absorb(&rec(EventKind::DriverLoad, ImageVerdict::KnownBad as u8));
        s.absorb(&rec(EventKind::PtraceAttach, 1));
        s.absorb(&rec(EventKind::VmRead, 0));
        s.absorb(&rec(EventKind::Armed, 0));
        assert_eq!(s.handles_stripped, 1);
        assert_eq!(s.remote_threads, 1);
        assert_eq!(s.unsigned_drivers, 1);
        assert_eq!(s.known_bad_drivers, 2);
        assert_eq!(s.access_blocked, 1);
        assert_eq!(s.access_observed, 1);
    }

    #[test]
    fn headers_must_increase() {
        let mut s = KernelSummary::default();
        let h = |seq, dropped| BatchHeader {
            count: 0,
            nonce: [0; 16],
            seq,
            dropped,
        };
        assert!(s.absorb_header(&h(1, 2)));
        assert!(!s.absorb_header(&h(1, 2)));
        assert!(s.absorb_header(&h(5, 1)));
        assert_eq!((s.batches, s.dropped, s.last_seq), (2, 3, 5));
        let d = s.since(&KernelSummary {
            dropped: 2,
            batches: 1,
            ..Default::default()
        });
        assert_eq!((d.dropped, d.batches), (1, 1));
    }

    #[test]
    fn statement_json_is_stable() {
        let st = TierStatement {
            game: "arena".into(),
            session_id: "s".into(),
            heartbeat_counter: 3,
            tier: Tier::Kernel,
            sensor: SensorState::Armed,
            kernel: Some(KernelSummary::default()),
        };
        let j = serde_json::to_string(&st).unwrap();
        assert!(j.contains("\"tier\":3"));
        assert!(j.contains("\"sensor\":\"armed\""));
        assert_eq!(serde_json::from_str::<TierStatement>(&j).unwrap(), st);
    }
}
