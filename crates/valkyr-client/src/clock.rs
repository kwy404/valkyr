//! Clock consistency: monotonic time against the wall clock and against
//! server times received in challenges.
//!
//! Speed hacks usually scale the timers a game reads. Comparing the local
//! monotonic clock with the server clock over a long enough window exposes
//! the scale factor; comparing it with the local wall clock exposes manual
//! clock changes. Both are reported as signals, the server decides.

use crate::signals::Check;
use serde::{Deserialize, Serialize};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Minimum server time span (ms) before a speed ratio is computed.
pub const MIN_SPEED_WINDOW_MS: u64 = 30_000;
/// Speed ratios outside `[1 - x, 1 + x]` (parts per million) are flagged.
pub const SPEED_TOLERANCE_PPM: u64 = 100_000;

/// Clock signal sent in heartbeats.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ClockSignal {
    /// `detected` when the wall clock jumped or the speed ratio is out of
    /// tolerance; `clear` once at least one sample was taken.
    pub status: Check,
    /// Number of wall clock jumps larger than the tolerance.
    pub wall_jumps: u32,
    /// Largest jump seen, milliseconds.
    pub max_wall_jump_ms: u64,
    /// Local monotonic progress per server progress, parts per million
    /// (1_000_000 means same speed). `None` until enough server time
    /// passed.
    pub speed_ppm: Option<u64>,
}

/// Tracks local clocks and server times.
#[derive(Debug, Clone)]
pub struct ClockGuard {
    origin: Instant,
    tolerance_ms: u64,
    last: Option<(u64, u64)>,
    wall_jumps: u32,
    max_jump_ms: u64,
    first_server: Option<(u64, u64)>,
    last_server: Option<(u64, u64)>,
}

impl Default for ClockGuard {
    fn default() -> Self {
        Self::new()
    }
}

/// Current wall clock in milliseconds since the Unix epoch (0 if the clock
/// is before the epoch).
pub fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

impl ClockGuard {
    /// Creates a guard with a 2 second wall clock tolerance.
    pub fn new() -> Self {
        Self::with_tolerance(2_000)
    }

    /// Creates a guard with a custom wall clock tolerance in milliseconds.
    pub fn with_tolerance(tolerance_ms: u64) -> Self {
        ClockGuard {
            origin: Instant::now(),
            tolerance_ms,
            last: None,
            wall_jumps: 0,
            max_jump_ms: 0,
            first_server: None,
            last_server: None,
        }
    }

    /// Milliseconds of monotonic time since the guard was created.
    pub fn monotonic_ms(&self) -> u64 {
        u64::try_from(self.origin.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// Samples the local clocks now.
    pub fn sample(&mut self) {
        let mono = self.monotonic_ms();
        self.sample_at(mono, wall_ms());
    }

    /// Records a sample of monotonic and wall time (both in milliseconds).
    pub fn sample_at(&mut self, monotonic_ms: u64, wall_ms: u64) {
        if let Some((m0, w0)) = self.last {
            let dm = i128::from(monotonic_ms) - i128::from(m0);
            let dw = i128::from(wall_ms) - i128::from(w0);
            let diff = (dw - dm).unsigned_abs();
            if diff > u128::from(self.tolerance_ms) {
                self.wall_jumps = self.wall_jumps.saturating_add(1);
                let d = u64::try_from(diff).unwrap_or(u64::MAX);
                self.max_jump_ms = self.max_jump_ms.max(d);
            }
        }
        self.last = Some((monotonic_ms, wall_ms));
    }

    /// Records a server time (from [`crate::protocol::Challenge`]) received
    /// now.
    pub fn observe_server_time(&mut self, server_time_ms: u64) {
        let mono = self.monotonic_ms();
        self.observe_server_time_at(mono, server_time_ms);
    }

    /// Records a server time received at a given monotonic time.
    pub fn observe_server_time_at(&mut self, monotonic_ms: u64, server_time_ms: u64) {
        if self.first_server.is_none() {
            self.first_server = Some((monotonic_ms, server_time_ms));
        }
        self.last_server = Some((monotonic_ms, server_time_ms));
    }

    /// Local monotonic progress per server progress in parts per million,
    /// once at least [`MIN_SPEED_WINDOW_MS`] of server time was observed.
    pub fn speed_ppm(&self) -> Option<u64> {
        let (m0, s0) = self.first_server?;
        let (m1, s1) = self.last_server?;
        let server_span = s1.checked_sub(s0)?;
        if server_span < MIN_SPEED_WINDOW_MS {
            return None;
        }
        let local_span = m1.checked_sub(m0)?;
        let ratio = u128::from(local_span) * 1_000_000 / u128::from(server_span);
        Some(u64::try_from(ratio).unwrap_or(u64::MAX))
    }

    /// Current signal.
    pub fn signal(&self) -> ClockSignal {
        let speed_ppm = self.speed_ppm();
        let speed_bad = speed_ppm.is_some_and(|r| r.abs_diff(1_000_000) > SPEED_TOLERANCE_PPM);
        let status = if self.wall_jumps > 0 || speed_bad {
            Check::Detected
        } else if self.last.is_some() || self.first_server.is_some() {
            Check::Clear
        } else {
            Check::NotChecked
        };
        ClockSignal {
            status,
            wall_jumps: self.wall_jumps,
            max_wall_jump_ms: self.max_jump_ms,
            speed_ppm,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steady_clocks_are_clear() {
        let mut g = ClockGuard::new();
        assert_eq!(g.signal().status, Check::NotChecked);
        for i in 0..10 {
            g.sample_at(i * 1000, 1_700_000_000_000 + i * 1000 + 50);
        }
        let s = g.signal();
        assert_eq!(s.status, Check::Clear);
        assert_eq!(s.wall_jumps, 0);
        g.sample();
        g.sample();
    }

    #[test]
    fn wall_jump_detected() {
        let mut g = ClockGuard::with_tolerance(1000);
        g.sample_at(0, 10_000);
        g.sample_at(1000, 11_000);
        g.sample_at(2000, 3_612_000);
        let s = g.signal();
        assert_eq!(s.status, Check::Detected);
        assert_eq!(s.wall_jumps, 1);
        assert_eq!(s.max_wall_jump_ms, 3_600_000);
    }

    #[test]
    fn speed_ratio() {
        let mut g = ClockGuard::new();
        g.observe_server_time_at(0, 1_000_000);
        g.observe_server_time_at(10_000, 1_010_000);
        assert_eq!(g.speed_ppm(), None, "window too short");
        g.observe_server_time_at(40_000, 1_040_000);
        assert_eq!(g.speed_ppm(), Some(1_000_000));
        assert_eq!(g.signal().status, Check::Clear);

        let mut fast = ClockGuard::new();
        fast.observe_server_time_at(0, 0);
        fast.observe_server_time_at(80_000, 40_000);
        assert_eq!(fast.speed_ppm(), Some(2_000_000));
        assert_eq!(fast.signal().status, Check::Detected);
        fast.observe_server_time(50_000);
    }
}
