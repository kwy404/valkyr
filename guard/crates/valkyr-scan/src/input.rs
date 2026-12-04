//! Synthetic input detection.
//!
//! Input produced by `SendInput` and similar APIs carries an "injected"
//! marker: the `LLMHF_INJECTED` and `LLKHF_INJECTED` flags, or a null
//! device handle in raw input. Valkyr does not install a system wide input
//! hook (that would see every keystroke on the machine). Instead the game
//! feeds the events it already receives for its own window into
//! [`InputMonitor`], which only counts them: no key codes, no positions.
//!
//! Legitimate software injects input too (accessibility tools, remote
//! desktop, controller remappers), so the signal is about share and
//! volume over a window, carries a modest weight, and is never decisive.

use crate::finding::{Finding, Signal};

/// Kind of input event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    /// Mouse movement or button.
    Mouse,
    /// Keyboard key.
    Keyboard,
}

/// Counts injected input over a rolling window of passes.
#[derive(Clone, Debug, Default)]
pub struct InputMonitor {
    mouse: (u64, u64),
    keys: (u64, u64),
}

/// Minimum events in a window before a share is meaningful.
pub const MIN_EVENTS: u64 = 200;
/// Injected share above which a finding is raised.
pub const SHARE_LIMIT: f64 = 0.2;

impl InputMonitor {
    /// Records one event the game received.
    pub fn record(&mut self, kind: InputKind, injected: bool) {
        let c = match kind {
            InputKind::Mouse => &mut self.mouse,
            InputKind::Keyboard => &mut self.keys,
        };
        c.0 += 1;
        if injected {
            c.1 += 1;
        }
    }

    /// Ends the window: returns a finding when the injected share is high,
    /// and resets the counters.
    pub fn take(&mut self) -> Option<Finding> {
        let (mt, mi) = std::mem::take(&mut self.mouse);
        let (kt, ki) = std::mem::take(&mut self.keys);
        let total = mt + kt;
        let injected = mi + ki;
        if total < MIN_EVENTS {
            return None;
        }
        let share = injected as f64 / total as f64;
        (share > SHARE_LIMIT).then(|| {
            Finding::new(Signal::SyntheticInput)
                .with("injected_share", share, "ratio")
                .with("injected_mouse", mi as f64, "count")
                .with("injected_keys", ki as f64, "count")
                .with("events", total as f64, "count")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_volume_and_share() {
        let mut m = InputMonitor::default();
        for i in 0..100 {
            m.record(InputKind::Mouse, i % 2 == 0);
        }
        assert!(m.take().is_none(), "too few events");
        for i in 0..1000 {
            m.record(InputKind::Mouse, i % 20 == 0);
        }
        assert!(m.take().is_none(), "5 percent is normal");
        for i in 0..1000 {
            m.record(
                if i % 2 == 0 {
                    InputKind::Mouse
                } else {
                    InputKind::Keyboard
                },
                i % 3 == 0,
            );
        }
        let f = m.take().unwrap();
        assert_eq!(f.signal, Signal::SyntheticInput);
        assert!(f.evidence[0].value > 0.3);
        assert!(m.take().is_none(), "counters reset");
    }
}
