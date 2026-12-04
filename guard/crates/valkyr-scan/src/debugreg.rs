//! Hardware breakpoints and exception based hooks.
//!
//! Hardware breakpoints (debug registers `Dr0` to `Dr3`, enabled in `Dr7`)
//! let a cheat run code whenever the game executes or touches an address,
//! without changing a single byte, by catching the resulting single step
//! exception in a vectored exception handler. Page guard hooks do the same
//! with `PAGE_GUARD` pages. The probes report the debug registers of every
//! game thread and count the single step, guard page and breakpoint
//! exceptions seen by an observer handler the scanner registers first;
//! this module turns both into findings.

use crate::finding::{Finding, Signal};

/// What an armed debug register triggers on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// Instruction execution.
    Execute,
    /// Data write.
    Write,
    /// I/O access (rare, needs CR4.DE).
    Io,
    /// Data read or write.
    ReadWrite,
}

/// One armed hardware breakpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Armed {
    /// Register index 0..3.
    pub index: u8,
    /// Address.
    pub addr: u64,
    /// Trigger kind.
    pub trigger: Trigger,
}

/// Debug registers of one thread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DebugRegs {
    /// Thread id.
    pub tid: u32,
    /// `Dr0` to `Dr3`.
    pub dr: [u64; 4],
    /// `Dr7`.
    pub dr7: u64,
}

/// Decodes the armed breakpoints from `Dr7`.
pub fn armed(r: &DebugRegs) -> Vec<Armed> {
    let mut out = Vec::new();
    for i in 0..4u8 {
        let enabled = (r.dr7 >> (i * 2)) & 0b11 != 0;
        if !enabled {
            continue;
        }
        let rw = (r.dr7 >> (16 + i * 4)) & 0b11;
        let trigger = match rw {
            0 => Trigger::Execute,
            1 => Trigger::Write,
            2 => Trigger::Io,
            _ => Trigger::ReadWrite,
        };
        out.push(Armed {
            index: i,
            addr: r.dr[i as usize],
            trigger,
        });
    }
    out
}

/// Findings for the debug registers of all game threads.
pub fn breakpoint_findings(threads: &[DebugRegs]) -> Option<Finding> {
    let mut total = 0usize;
    let mut exec = 0usize;
    let mut threads_hit = 0usize;
    for t in threads {
        let a = armed(t);
        if !a.is_empty() {
            threads_hit += 1;
        }
        exec += a.iter().filter(|b| b.trigger == Trigger::Execute).count();
        total += a.len();
    }
    (total > 0).then(|| {
        Finding::new(Signal::HardwareBreakpoint)
            .with("armed", total as f64, "count")
            .with("execute_breakpoints", exec as f64, "count")
            .with("threads", threads_hit as f64, "count")
    })
}

/// Exception counters kept by the observer handler.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExceptionCounts {
    /// `STATUS_SINGLE_STEP`.
    pub single_step: u64,
    /// `STATUS_GUARD_PAGE_VIOLATION`.
    pub guard_page: u64,
    /// `STATUS_BREAKPOINT`.
    pub breakpoint: u64,
}

impl ExceptionCounts {
    /// Counts gained since `earlier`.
    pub fn since(&self, earlier: &ExceptionCounts) -> ExceptionCounts {
        ExceptionCounts {
            single_step: self.single_step.saturating_sub(earlier.single_step),
            guard_page: self.guard_page.saturating_sub(earlier.guard_page),
            breakpoint: self.breakpoint.saturating_sub(earlier.breakpoint),
        }
    }

    /// Total.
    pub fn total(&self) -> u64 {
        self.single_step + self.guard_page + self.breakpoint
    }
}

/// A finding when a pass saw at least `min` unexpected exceptions. Games
/// with an anti tamper layer that uses exceptions set a higher `min` or
/// turn the check off in their policy.
pub fn exception_finding(delta: &ExceptionCounts, min: u64) -> Option<Finding> {
    (delta.total() >= min.max(1)).then(|| {
        Finding::new(Signal::UnexpectedException)
            .with("single_step", delta.single_step as f64, "count")
            .with("guard_page", delta.guard_page as f64, "count")
            .with("breakpoint", delta.breakpoint as f64, "count")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_dr7() {
        let r = DebugRegs {
            tid: 1,
            dr: [0x10, 0x20, 0x30, 0x40],
            dr7: 0b01 | (0b10 << 4) | (0b01 << 20) | (0b11 << 24),
        };
        let a = armed(&r);
        assert_eq!(
            a,
            [
                Armed {
                    index: 0,
                    addr: 0x10,
                    trigger: Trigger::Execute
                },
                Armed {
                    index: 2,
                    addr: 0x30,
                    trigger: Trigger::ReadWrite
                }
            ]
        );
        assert!(armed(&DebugRegs {
            dr: [1, 2, 3, 4],
            ..Default::default()
        })
        .is_empty());
    }

    #[test]
    fn findings() {
        let clean = DebugRegs::default();
        assert!(breakpoint_findings(&[clean]).is_none());
        let hot = DebugRegs {
            tid: 2,
            dr: [0x1000, 0, 0, 0],
            dr7: 1,
        };
        let f = breakpoint_findings(&[clean, hot]).unwrap();
        assert_eq!(f.evidence[0].value, 1.0);
        assert_eq!(f.evidence[1].value, 1.0);
        let a = ExceptionCounts {
            single_step: 5,
            guard_page: 1,
            breakpoint: 0,
        };
        let b = ExceptionCounts {
            single_step: 9,
            guard_page: 1,
            breakpoint: 2,
        };
        let d = b.since(&a);
        assert_eq!(d.total(), 6);
        assert!(exception_finding(&d, 10).is_none());
        assert!(exception_finding(&d, 3).is_some());
        assert!(exception_finding(&ExceptionCounts::default(), 0).is_none());
    }
}
