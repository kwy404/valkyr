//! Inline hook detection on function prologues.
//!
//! Two complementary checks:
//!
//! * [`decode`] recognizes the usual redirect stubs written over the first
//!   bytes of a function (relative and absolute jumps, `mov reg, imm64;
//!   jmp reg`, `push imm32; ret`, `int3`). A redirect whose target is
//!   inside a loaded image is how some system DLLs forward calls (for
//!   example `kernel32` stubs jumping into `kernelbase`) and is not
//!   reported on its own; a redirect into memory no image backs is.
//! * [`PrologueWatch`] remembers the first bytes of every watched export
//!   when the scanner starts and reports any later change, whatever it is.

use crate::finding::{Finding, Signal};
use crate::model::ModuleMap;
use std::collections::HashMap;

/// Bytes remembered per function.
pub const PROLOGUE_LEN: usize = 16;

/// A recognized redirect at the start of a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Redirect {
    /// `E9 rel32` or `EB rel8`.
    RelJump(u64),
    /// `FF 25 disp32`: jump through the pointer stored at the given
    /// address (RIP relative on x86_64).
    IndirectJump {
        /// Address of the pointer.
        slot: u64,
    },
    /// `mov rax|r11, imm64; jmp rax|r11`.
    AbsJump(u64),
    /// `push imm32; ret`.
    PushRet(u64),
    /// `int3` (software breakpoint, or a breakpoint based hook).
    Breakpoint,
}

/// Recognizes a redirect stub. `addr` is where `b` was read from.
pub fn decode(b: &[u8], addr: u64) -> Option<Redirect> {
    let i32_at = |o: usize| -> Option<i64> {
        Some(i32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?) as i64)
    };
    let u64_at =
        |o: usize| -> Option<u64> { Some(u64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?)) };
    match b {
        [0xe9, ..] => Some(Redirect::RelJump(
            addr.wrapping_add(5).wrapping_add(i32_at(1)? as u64),
        )),
        [0xeb, r, ..] => Some(Redirect::RelJump(
            addr.wrapping_add(2).wrapping_add(*r as i8 as i64 as u64),
        )),
        [0xff, 0x25, ..] => Some(Redirect::IndirectJump {
            slot: addr.wrapping_add(6).wrapping_add(i32_at(2)? as u64),
        }),
        [0x48, 0xb8, ..] if b.get(10..12) == Some(&[0xff, 0xe0]) => {
            Some(Redirect::AbsJump(u64_at(2)?))
        }
        [0x49, 0xbb, ..] if b.get(10..13) == Some(&[0x41, 0xff, 0xe3]) => {
            Some(Redirect::AbsJump(u64_at(2)?))
        }
        [0x68, ..] if b.get(5) == Some(&0xc3) => Some(Redirect::PushRet(i32_at(1)? as u64)),
        [0xcc, ..] => Some(Redirect::Breakpoint),
        _ => None,
    }
}

/// What a redirect leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookVerdict {
    /// The redirect found.
    pub redirect: Redirect,
    /// Final target, when it could be resolved.
    pub target: Option<u64>,
    /// The target lies in no loaded image.
    pub outside_images: bool,
}

/// Classifies the prologue `b` read at `addr`. `read_ptr` reads a pointer
/// sized value from the game's own memory (for indirect jumps).
pub fn classify<P: FnMut(u64) -> Option<u64>>(
    b: &[u8],
    addr: u64,
    modules: &ModuleMap,
    mut read_ptr: P,
) -> Option<HookVerdict> {
    let redirect = decode(b, addr)?;
    let target = match redirect {
        Redirect::RelJump(t) | Redirect::AbsJump(t) | Redirect::PushRet(t) => Some(t),
        Redirect::IndirectJump { slot } => read_ptr(slot),
        Redirect::Breakpoint => None,
    };
    let outside_images = match target {
        Some(t) => !modules.contains(t),
        None => false,
    };
    Some(HookVerdict {
        redirect,
        target,
        outside_images,
    })
}

/// Baseline of function prologues, keyed by `module!function`.
#[derive(Clone, Debug, Default)]
pub struct PrologueWatch {
    base: HashMap<String, (u64, Vec<u8>)>,
}

impl PrologueWatch {
    /// Records the prologue of one function.
    pub fn remember(&mut self, key: &str, addr: u64, bytes: &[u8]) {
        let n = bytes.len().min(PROLOGUE_LEN);
        self.base
            .insert(key.to_string(), (addr, bytes[..n].to_vec()));
    }

    /// Number of functions watched.
    pub fn len(&self) -> usize {
        self.base.len()
    }

    /// Returns true when nothing is watched.
    pub fn is_empty(&self) -> bool {
        self.base.is_empty()
    }

    /// Watched functions with their addresses.
    pub fn entries(&self) -> impl Iterator<Item = (&str, u64)> {
        self.base.iter().map(|(k, (a, _))| (k.as_str(), *a))
    }

    /// Compares the current bytes of `key` with the baseline and classifies
    /// them. Returns a finding when the prologue changed since the baseline
    /// or redirects outside every image. `subject` is the reported name.
    pub fn check<P: FnMut(u64) -> Option<u64>>(
        &self,
        key: &str,
        now: &[u8],
        modules: &ModuleMap,
        read_ptr: P,
        subject: &str,
    ) -> Option<Finding> {
        let (addr, before) = self.base.get(key)?;
        let n = before.len().min(now.len());
        let changed = before[..n] != now[..n];
        let verdict = classify(now, *addr, modules, read_ptr);
        let outside = verdict.as_ref().is_some_and(|v| v.outside_images);
        if !changed && !outside {
            return None;
        }
        let differing = before[..n]
            .iter()
            .zip(&now[..n])
            .filter(|(a, b)| a != b)
            .count();
        let mut f = Finding::new(Signal::InlineHook)
            .subject(subject)
            .with("bytes_changed", differing as f64, "bytes")
            .with("redirect_outside_images", outside as u8 as f64, "bool");
        if verdict.is_none() {
            // A change that is not a known stub: still a patch, lower weight.
            f = f.weight(0.3);
        }
        Some(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ModuleInfo;

    fn map() -> ModuleMap {
        ModuleMap::new(vec![
            ModuleInfo {
                base: 0x1000_0000,
                size: 0x10_0000,
                name: "kernel32.dll".into(),
                path: String::new(),
            },
            ModuleInfo {
                base: 0x2000_0000,
                size: 0x10_0000,
                name: "kernelbase.dll".into(),
                path: String::new(),
            },
        ])
    }

    #[test]
    fn decodes_stubs() {
        let a = 0x1000_0100u64;
        assert_eq!(
            decode(&[0xe9, 0x10, 0, 0, 0], a),
            Some(Redirect::RelJump(a + 5 + 0x10))
        );
        assert_eq!(
            decode(&[0xe9, 0xfb, 0xff, 0xff, 0xff], a),
            Some(Redirect::RelJump(a))
        );
        assert_eq!(decode(&[0xeb, 0xfe], a), Some(Redirect::RelJump(a)));
        assert_eq!(
            decode(&[0xff, 0x25, 0, 0, 0, 0], a),
            Some(Redirect::IndirectJump { slot: a + 6 })
        );
        let mut mov = vec![0x48, 0xb8];
        mov.extend_from_slice(&0xdead_beef_0000u64.to_le_bytes());
        mov.extend_from_slice(&[0xff, 0xe0]);
        assert_eq!(decode(&mov, a), Some(Redirect::AbsJump(0xdead_beef_0000)));
        let mut r11 = vec![0x49, 0xbb];
        r11.extend_from_slice(&0x1234u64.to_le_bytes());
        r11.extend_from_slice(&[0x41, 0xff, 0xe3]);
        assert_eq!(decode(&r11, a), Some(Redirect::AbsJump(0x1234)));
        assert_eq!(
            decode(&[0x68, 0x78, 0x56, 0x34, 0x12, 0xc3], a),
            Some(Redirect::PushRet(0x1234_5678))
        );
        assert_eq!(decode(&[0xcc, 0x90], a), Some(Redirect::Breakpoint));
        assert_eq!(decode(&[0x48, 0x89, 0x5c, 0x24, 0x08], a), None);
        assert_eq!(decode(&[0x48, 0xb8, 1, 2, 3], a), None);
        assert_eq!(decode(&[0xe9, 1], a), None);
    }

    #[test]
    fn forwarding_stub_into_another_image_is_fine() {
        let a = 0x1000_0100u64;
        let slot_target = 0x2000_0500u64;
        let v = classify(&[0xff, 0x25, 0x10, 0, 0, 0], a, &map(), |s| {
            (s == a + 0x16).then_some(slot_target)
        })
        .unwrap();
        assert_eq!(v.target, Some(slot_target));
        assert!(!v.outside_images);
        let v = classify(&[0xe9, 0, 0, 0, 0x40], a, &map(), |_| None).unwrap();
        assert!(v.outside_images);
    }

    #[test]
    fn watch_reports_changes_and_outside_redirects() {
        let mut w = PrologueWatch::default();
        let clean = [0x48, 0x89, 0x5c, 0x24, 0x08, 0x57];
        w.remember("ntdll!NtReadVirtualMemory", 0x1000_0000, &clean);
        // Unchanged: nothing.
        assert!(w
            .check("ntdll!NtReadVirtualMemory", &clean, &map(), |_| None, "x")
            .is_none());
        // Patched into a jump to unbacked memory.
        let f = w
            .check(
                "ntdll!NtReadVirtualMemory",
                &[0xe9, 0, 0, 0, 0x40, 0x57],
                &map(),
                |_| None,
                "x",
            )
            .unwrap();
        assert_eq!(f.signal, Signal::InlineHook);
        assert_eq!(f.weight, Signal::InlineHook.default_weight());
        assert_eq!(f.evidence[1].value, 1.0);
        // Changed but not a known stub: reported with a lower weight.
        let f = w
            .check(
                "ntdll!NtReadVirtualMemory",
                &[0x90; 6],
                &map(),
                |_| None,
                "x",
            )
            .unwrap();
        assert_eq!(f.weight, 0.3);
        assert!(w.check("unknown", &clean, &map(), |_| None, "x").is_none());
    }

    #[test]
    fn preexisting_outside_redirect_is_reported_without_change() {
        let mut w = PrologueWatch::default();
        let hooked = [0xe9, 0, 0, 0, 0x40];
        w.remember("k", 0x1000_0000, &hooked);
        assert!(w.check("k", &hooked, &map(), |_| None, "x").is_some());
    }
}
