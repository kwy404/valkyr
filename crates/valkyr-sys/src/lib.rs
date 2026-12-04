//! Small, audited operating system calls used by `valkyr-client`.
//!
//! This crate is the only place on the client side of valkyr that contains
//! `unsafe` code. Every function here looks at the **current process only**:
//! nothing in this crate opens, reads or writes another process, loads a
//! driver, or installs hooks.
//!
//! Each function returns a plain value ([`Probe`] or [`Option`]) so that a
//! platform without support simply reports [`Probe::Unsupported`] or `None`
//! instead of failing to compile or panicking.
//!
//! | Function | Windows | Linux | macOS |
//! |---|---|---|---|
//! | [`debugger_present`] | `IsDebuggerPresent` | `TracerPid` in `/proc/self/status` | `sysctl` `P_TRACED` |
//! | [`hardware_breakpoints_on_current_thread`] | `GetThreadContext` (x86_64) | unsupported | unsupported |
//! | [`hypervisor_bit`] | CPUID leaf 1 (x86/x86_64) | CPUID leaf 1 | CPUID leaf 1 (Intel only) |
//! | [`own_module_paths`] | `K32EnumProcessModules` | `/proc/self/maps` | `None` |
//! | [`windows_covering`] | `GetWindow` z order walk | `None` | `None` |
//! | [`own_code_section`] | in memory PE headers | `/proc/self/maps` + `/proc/self/mem` | `None` |

#![deny(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(any(target_os = "linux", test))]
mod maps;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

/// Result of a yes or no probe that may not be available on every platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Probe {
    /// The probe ran and found the condition.
    Detected,
    /// The probe ran and did not find the condition.
    Clear,
    /// The probe is not available on this platform or the OS call failed.
    Unsupported,
}

impl Probe {
    /// Builds a probe result from a boolean (`true` means detected).
    pub fn from_detected(detected: bool) -> Probe {
        if detected {
            Probe::Detected
        } else {
            Probe::Clear
        }
    }

    /// Returns `true` only for [`Probe::Detected`].
    pub fn is_detected(self) -> bool {
        self == Probe::Detected
    }
}

/// A screen rectangle in virtual screen coordinates (pixels).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct WindowRect {
    /// Left edge (inclusive).
    pub left: i32,
    /// Top edge (inclusive).
    pub top: i32,
    /// Right edge (exclusive).
    pub right: i32,
    /// Bottom edge (exclusive).
    pub bottom: i32,
}

impl WindowRect {
    /// Returns `true` when the two rectangles share at least one pixel.
    pub fn intersects(&self, other: &WindowRect) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }

    /// Returns `true` when the rectangle has no area.
    pub fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }
}

/// A top level window that sits above the game window in z order and
/// overlaps it.
///
/// The raw title is returned here so that `valkyr-client` can hash it with a
/// per session salt; it is never meant to leave the machine as plain text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CoveringWindow {
    /// Window title. Empty for windows owned by the current process (their
    /// title is not read to avoid sending window messages to ourselves).
    pub title: String,
    /// Window rectangle.
    pub rect: WindowRect,
    /// `WS_EX_TOPMOST` is set.
    pub topmost: bool,
    /// `WS_EX_LAYERED` is set (per pixel alpha, typical for overlays).
    pub layered: bool,
    /// `WS_EX_TRANSPARENT` is set (mouse input passes through).
    pub transparent: bool,
    /// The window belongs to the current process.
    pub same_process: bool,
}

/// Reports whether a debugger is attached to the current process.
///
/// * Windows: `IsDebuggerPresent`.
/// * Linux: non zero `TracerPid` in `/proc/self/status`.
/// * macOS: `P_TRACED` flag from `sysctl(KERN_PROC_PID)` for our own pid.
/// * Elsewhere: [`Probe::Unsupported`].
pub fn debugger_present() -> Probe {
    #[cfg(windows)]
    {
        windows::debugger_present()
    }
    #[cfg(target_os = "linux")]
    {
        linux::debugger_present()
    }
    #[cfg(target_os = "macos")]
    {
        macos::debugger_present()
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        Probe::Unsupported
    }
}

/// Reports whether any of the x86_64 debug address registers `Dr0` to `Dr3`
/// is set on the calling thread.
///
/// Only implemented on Windows x86_64. Reading the context of the running
/// thread through `GetThreadContext(GetCurrentThread())` is best effort:
/// the general purpose registers it returns are meaningless, but the debug
/// registers are reported by the kernel and are what this probe needs. A
/// failing call yields [`Probe::Unsupported`].
pub fn hardware_breakpoints_on_current_thread() -> Probe {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        windows::hardware_breakpoints_on_current_thread()
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        Probe::Unsupported
    }
}

/// Reads the CPUID "hypervisor present" bit (leaf 1, ECX bit 31).
///
/// This is a hint only: plenty of honest players run under a hypervisor
/// (cloud gaming, Windows virtualization based security, WSL2). It must
/// never be treated as proof of cheating.
pub fn hypervisor_bit() -> Probe {
    #[cfg(target_arch = "x86_64")]
    {
        // `__cpuid` is an unsafe fn on older compilers and safe on newer
        // ones, hence the allow.
        #[allow(unused_unsafe)]
        // SAFETY: CPUID is available on every x86_64 CPU and leaf 1 is
        // always defined; the instruction has no memory side effects.
        let leaf = unsafe { core::arch::x86_64::__cpuid(1) };
        Probe::from_detected(leaf.ecx & (1 << 31) != 0)
    }
    #[cfg(all(target_arch = "x86", target_feature = "sse"))]
    {
        #[allow(unused_unsafe)]
        // SAFETY: every CPU with SSE supports CPUID and leaf 1; the
        // instruction has no memory side effects.
        let leaf = unsafe { core::arch::x86::__cpuid(1) };
        Probe::from_detected(leaf.ecx & (1 << 31) != 0)
    }
    #[cfg(not(any(
        target_arch = "x86_64",
        all(target_arch = "x86", target_feature = "sse")
    )))]
    {
        Probe::Unsupported
    }
}

/// Lists the file paths of the modules (DLLs, shared objects, the main
/// executable) mapped into the current process.
///
/// * Windows: `K32EnumProcessModules` + `GetModuleFileNameW` on our own
///   process.
/// * Linux: unique file backed mappings from `/proc/self/maps`.
/// * Elsewhere: `None`.
pub fn own_module_paths() -> Option<Vec<String>> {
    #[cfg(windows)]
    {
        windows::own_module_paths()
    }
    #[cfg(target_os = "linux")]
    {
        linux::own_module_paths()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        None
    }
}

/// Lists visible top level windows that are above `game_window` in z order
/// and overlap its rectangle.
///
/// `game_window` is the raw `HWND` of the game window, as an integer. The
/// walk follows `GetWindow(GW_HWNDPREV)` from the game window towards the
/// top of the z order. Minimized, invisible and empty windows are skipped.
/// Returns `None` on other platforms or when `game_window` is not a window.
pub fn windows_covering(game_window: isize) -> Option<Vec<CoveringWindow>> {
    #[cfg(windows)]
    {
        windows::windows_covering(game_window)
    }
    #[cfg(not(windows))]
    {
        let _ = game_window;
        None
    }
}

/// Returns the address and a copy of the executable code section of the
/// main module of the current process.
///
/// * Windows: the `.text` section (or first executable section) found by
///   parsing the in memory PE headers of `GetModuleHandleW(NULL)`.
/// * Linux: the first `r-xp` mapping of the main executable, read through
///   `/proc/self/mem`.
/// * Elsewhere: `None`.
///
/// The address is the start of the section in memory. The bytes are stable
/// for the lifetime of the process unless something patches the code (for
/// example a software breakpoint or an inline hook), which is exactly what
/// callers want to notice. They are not stable across runs when the loader
/// applies relocations to the section.
pub fn own_code_section() -> Option<(usize, Vec<u8>)> {
    #[cfg(windows)]
    {
        windows::own_code_section()
    }
    #[cfg(target_os = "linux")]
    {
        linux::own_code_section()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_helpers() {
        assert_eq!(Probe::from_detected(true), Probe::Detected);
        assert_eq!(Probe::from_detected(false), Probe::Clear);
        assert!(Probe::Detected.is_detected());
        assert!(!Probe::Unsupported.is_detected());
    }

    #[test]
    fn rect_intersection() {
        let a = WindowRect {
            left: 0,
            top: 0,
            right: 100,
            bottom: 100,
        };
        let b = WindowRect {
            left: 50,
            top: 50,
            right: 150,
            bottom: 150,
        };
        let c = WindowRect {
            left: 100,
            top: 0,
            right: 200,
            bottom: 100,
        };
        assert!(a.intersects(&b));
        assert!(b.intersects(&a));
        assert!(!a.intersects(&c));
        assert!(!a.is_empty());
        assert!(WindowRect::default().is_empty());
    }

    #[test]
    fn debugger_probe_runs() {
        // Tests may run under a debugger, so only the call itself is checked.
        let p = debugger_present();
        if cfg!(any(windows, target_os = "linux", target_os = "macos")) {
            assert_ne!(p, Probe::Unsupported);
        }
    }

    #[test]
    fn hardware_breakpoint_probe_runs() {
        let p = hardware_breakpoints_on_current_thread();
        if !cfg!(all(windows, target_arch = "x86_64")) {
            assert_eq!(p, Probe::Unsupported);
        }
    }

    #[test]
    fn hypervisor_probe_runs() {
        let p = hypervisor_bit();
        if cfg!(target_arch = "x86_64") {
            assert_ne!(p, Probe::Unsupported);
        }
    }

    #[test]
    fn module_paths_are_sensible() {
        let paths = own_module_paths();
        if cfg!(any(windows, target_os = "linux")) {
            let paths = paths.expect("module list should be available");
            assert!(!paths.is_empty());
            assert!(paths.iter().all(|p| !p.is_empty()));
        } else {
            assert!(paths.is_none());
        }
    }

    #[test]
    fn covering_with_invalid_window_is_none() {
        assert!(windows_covering(0).is_none());
    }

    #[test]
    fn code_section_is_stable() {
        let first = own_code_section();
        if cfg!(any(windows, target_os = "linux")) {
            let (addr, bytes) = first.expect("code section should be readable");
            assert!(addr != 0);
            assert!(!bytes.is_empty());
            let (addr2, bytes2) = own_code_section().expect("second read");
            assert_eq!(addr, addr2);
            assert_eq!(bytes.len(), bytes2.len());
        } else {
            assert!(first.is_none());
        }
    }
}
