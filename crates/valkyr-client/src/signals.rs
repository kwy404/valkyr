//! Tamper signals, their collector and a jittered scheduler.
//!
//! Every signal is a small [`Check`] (or a struct with a [`Check`] status
//! plus minimal, privacy preserving details). Signals only look at the game
//! process itself; the two that look beyond it (the module list compared to
//! an allow list, and windows covering the game window) are off unless the
//! game opts in through [`SignalConfig`].

use crate::clock::{ClockGuard, ClockSignal};
use crate::hex::Hex32;
use crate::integrity::CodeWatch;
use crate::protocol::{check_code, Encoder};
use crate::rng::{entropy_u64, SplitMix};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::hint::black_box;
use std::time::{Duration, Instant};
use valkyr_sys::Probe;

/// State of one signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    /// The check was not run (disabled or not opted in).
    #[default]
    NotChecked,
    /// The check is not available on this platform.
    Unsupported,
    /// The check ran and found nothing.
    Clear,
    /// The check ran and found the condition.
    Detected,
}

impl From<Probe> for Check {
    fn from(p: Probe) -> Self {
        match p {
            Probe::Detected => Check::Detected,
            Probe::Clear => Check::Clear,
            Probe::Unsupported => Check::Unsupported,
        }
    }
}

impl Check {
    /// Returns `true` for [`Check::Detected`].
    pub fn is_detected(self) -> bool {
        self == Check::Detected
    }
}

/// Result of the opt in module list check.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ModuleSignal {
    /// Overall status (`detected` when at least one module is unexpected).
    pub status: Check,
    /// Number of unexpected modules.
    pub count: u32,
    /// SHA-256 of each unexpected module file name (lowercase, no
    /// directory), deduplicated. Full paths are never sent.
    pub name_hashes: Vec<Hex32>,
}

/// One window covering the game window, without its title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverlayWindow {
    /// SHA-256 of a per session salt followed by the UTF-8 title. Lets the
    /// server see that the same window shows up repeatedly within a session
    /// without learning the title.
    pub title_hash: Hex32,
    /// Window is always on top.
    pub topmost: bool,
    /// Window is layered (per pixel alpha).
    pub layered: bool,
    /// Window lets mouse input through.
    pub transparent: bool,
    /// Window belongs to the game process itself.
    pub same_process: bool,
}

/// Result of the opt in overlay check.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OverlaySignal {
    /// `detected` when a window of another process is layered and click
    /// through over the game (the usual shape of an ESP overlay, but also
    /// of some legitimate overlays: treat as a hint).
    pub status: Check,
    /// Covering windows.
    pub windows: Vec<OverlayWindow>,
}

/// All signals of one heartbeat.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Signals {
    /// A debugger is attached to the game process.
    pub debugger: Check,
    /// Hardware breakpoints are set on the collecting thread.
    pub hardware_breakpoints: Check,
    /// Timing of a small fixed workload shows single stepping like stalls.
    pub timing_anomaly: Check,
    /// The CPU reports a hypervisor. Hint only, never evidence of cheating.
    pub hypervisor: Check,
    /// `LD_PRELOAD` (Linux) or `DYLD_INSERT_LIBRARIES` (macOS) is set for
    /// the game process.
    pub preload_env: Check,
    /// Opt in: modules loaded in the game process outside the allow list.
    pub unexpected_modules: ModuleSignal,
    /// Opt in: windows covering the game window.
    pub overlay_windows: OverlaySignal,
    /// Clock consistency.
    pub clock: ClockSignal,
    /// The in memory code section changed since startup.
    pub code_drift: Check,
}

impl Signals {
    /// Canonical encoding used inside the heartbeat signing bytes: a
    /// sequence of frames (4 byte big endian length + bytes), in this order:
    ///
    /// 1. `debugger`, `hardware_breakpoints`, `timing_anomaly`,
    ///    `hypervisor`, `preload_env`: one byte each
    ///    (`not_checked`=0, `unsupported`=1, `clear`=2, `detected`=3)
    /// 2. `unexpected_modules`: status byte, `count` (u64), number of
    ///    hashes (u64), then each hash (32 bytes)
    /// 3. `overlay_windows`: status byte, number of windows (u64), then per
    ///    window its title hash (32 bytes) and a flag byte (bit 0 topmost,
    ///    bit 1 layered, bit 2 transparent, bit 3 same process)
    /// 4. `clock`: status byte, `wall_jumps` (u64), `max_wall_jump_ms`
    ///    (u64), `speed_ppm` (u64 or empty frame)
    /// 5. `code_drift`: status byte
    ///
    /// Integers are 8 byte big endian.
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Encoder::new();
        for c in [
            self.debugger,
            self.hardware_breakpoints,
            self.timing_anomaly,
            self.hypervisor,
            self.preload_env,
        ] {
            e.u8(check_code(c));
        }
        let m = &self.unexpected_modules;
        e.u8(check_code(m.status));
        e.u64(u64::from(m.count));
        e.u64(m.name_hashes.len() as u64);
        for h in &m.name_hashes {
            e.bytes(&h.0);
        }
        let o = &self.overlay_windows;
        e.u8(check_code(o.status));
        e.u64(o.windows.len() as u64);
        for w in &o.windows {
            e.bytes(&w.title_hash.0);
            let flags = u8::from(w.topmost)
                | (u8::from(w.layered) << 1)
                | (u8::from(w.transparent) << 2)
                | (u8::from(w.same_process) << 3);
            e.u8(flags);
        }
        let c = &self.clock;
        e.u8(check_code(c.status));
        e.u64(u64::from(c.wall_jumps));
        e.u64(c.max_wall_jump_ms);
        match c.speed_ppm {
            Some(v) => e.u64(v),
            None => e.bytes(&[]),
        }
        e.u8(check_code(self.code_drift));
        e.finish()
    }

    /// Names of the signals in the `detected` state, excluding the hint
    /// only `hypervisor` signal.
    pub fn raised(&self) -> Vec<&'static str> {
        let all = [
            ("debugger", self.debugger),
            ("hardware_breakpoints", self.hardware_breakpoints),
            ("timing_anomaly", self.timing_anomaly),
            ("preload_env", self.preload_env),
            ("unexpected_modules", self.unexpected_modules.status),
            ("overlay_windows", self.overlay_windows.status),
            ("clock", self.clock.status),
            ("code_drift", self.code_drift),
        ];
        all.iter()
            .filter(|(_, c)| c.is_detected())
            .map(|(n, _)| *n)
            .collect()
    }
}

/// Which signals to collect. Checks on the game process itself default to
/// on; the two checks that look beyond it default to off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignalConfig {
    /// Run the debugger check.
    pub debugger: bool,
    /// Run the hardware breakpoint check (on the collecting thread).
    pub hardware_breakpoints: bool,
    /// Run the timing check.
    pub timing: bool,
    /// Read the CPUID hypervisor bit.
    pub hypervisor: bool,
    /// Check the preload environment variables of the game process.
    pub preload_env: bool,
    /// Hash the code section at startup and compare on each collection.
    pub code_drift: bool,
    /// Opt in: allow list for the module check. Entries containing a `/`
    /// or `\` are path prefixes (for example `C:/Windows/` or `/usr/lib/`),
    /// other entries are file names (for example `steam_api64.dll`).
    /// Matching is case insensitive on Windows and macOS. The main
    /// executable is always allowed. `None` disables the check.
    pub module_allow_list: Option<Vec<String>>,
    /// Opt in: raw window handle (`HWND` as integer) of the game window for
    /// the overlay check. `None` disables the check.
    pub overlay_window: Option<isize>,
    /// Salt for window title hashes. `None` draws a random salt per
    /// collector (per session), which is the privacy preserving default.
    pub title_salt: Option<[u8; 32]>,
}

impl Default for SignalConfig {
    fn default() -> Self {
        SignalConfig {
            debugger: true,
            hardware_breakpoints: true,
            timing: true,
            hypervisor: true,
            preload_env: true,
            code_drift: true,
            module_allow_list: None,
            overlay_window: None,
            title_salt: None,
        }
    }
}

/// Collects [`Signals`] according to a [`SignalConfig`].
#[derive(Debug)]
pub struct SignalCollector {
    config: SignalConfig,
    salt: [u8; 32],
    code_watch: Option<CodeWatch>,
    clock: ClockGuard,
}

impl SignalCollector {
    /// Creates a collector. When code drift is enabled the code section
    /// baseline is recorded now, so create the collector early.
    pub fn new(config: SignalConfig) -> Self {
        let salt = config.title_salt.unwrap_or_else(|| {
            let mut s = [0u8; 32];
            if getrandom::getrandom(&mut s).is_err() {
                for chunk in s.chunks_mut(8) {
                    chunk.copy_from_slice(&entropy_u64().to_le_bytes());
                }
            }
            s
        });
        let code_watch = config.code_drift.then(CodeWatch::new);
        SignalCollector {
            config,
            salt,
            code_watch,
            clock: ClockGuard::new(),
        }
    }

    /// The configuration in use.
    pub fn config(&self) -> &SignalConfig {
        &self.config
    }

    /// Clock guard, to feed it server times
    /// ([`ClockGuard::observe_server_time`]).
    pub fn clock_mut(&mut self) -> &mut ClockGuard {
        &mut self.clock
    }

    /// Runs the enabled checks.
    pub fn collect(&mut self) -> Signals {
        let c = &self.config;
        let mut s = Signals::default();
        if c.debugger {
            s.debugger = valkyr_sys::debugger_present().into();
        }
        if c.hardware_breakpoints {
            s.hardware_breakpoints = valkyr_sys::hardware_breakpoints_on_current_thread().into();
        }
        if c.timing {
            s.timing_anomaly = timing_anomaly();
        }
        if c.hypervisor {
            s.hypervisor = valkyr_sys::hypervisor_bit().into();
        }
        if c.preload_env {
            s.preload_env = preload_env();
        }
        if let Some(allow) = &c.module_allow_list {
            s.unexpected_modules = match valkyr_sys::own_module_paths() {
                Some(paths) => {
                    let exe = std::env::current_exe()
                        .ok()
                        .and_then(|p| p.to_str().map(String::from));
                    module_signal(&paths, allow, exe.as_deref())
                }
                None => ModuleSignal {
                    status: Check::Unsupported,
                    ..ModuleSignal::default()
                },
            };
        }
        if let Some(hwnd) = c.overlay_window {
            s.overlay_windows = match valkyr_sys::windows_covering(hwnd) {
                Some(list) => overlay_signal(&list, &self.salt),
                None => OverlaySignal {
                    status: Check::Unsupported,
                    windows: Vec::new(),
                },
            };
        }
        if let Some(w) = &self.code_watch {
            s.code_drift = w.check();
        }
        self.clock.sample();
        s.clock = self.clock.signal();
        s
    }
}

/// Checks `LD_PRELOAD` (Linux) or `DYLD_INSERT_LIBRARIES` (macOS) of the
/// current process. Other platforms report `unsupported`.
pub fn preload_env() -> Check {
    let var = if cfg!(target_os = "linux") {
        "LD_PRELOAD"
    } else if cfg!(target_os = "macos") {
        "DYLD_INSERT_LIBRARIES"
    } else {
        return Check::Unsupported;
    };
    match std::env::var_os(var) {
        Some(v) if !v.is_empty() => Check::Detected,
        _ => Check::Clear,
    }
}

fn normalize_path(p: &str) -> String {
    let s = p.replace('\\', "/");
    if cfg!(any(windows, target_os = "macos")) {
        s.to_lowercase()
    } else {
        s
    }
}

fn file_name(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

/// Compares module paths against an allow list and returns only a count
/// and the hashes of the unexpected file names. `exe` (the main executable
/// path) is always allowed.
pub fn module_signal(paths: &[String], allow: &[String], exe: Option<&str>) -> ModuleSignal {
    let allow: Vec<String> = allow.iter().map(|a| normalize_path(a)).collect();
    let exe = exe.map(normalize_path);
    let mut count: u32 = 0;
    let mut hashes: Vec<Hex32> = Vec::new();
    for p in paths {
        let n = normalize_path(p);
        if exe.as_deref() == Some(n.as_str()) {
            continue;
        }
        let name = file_name(&n);
        let allowed = allow.iter().any(|a| {
            if a.contains('/') {
                n.starts_with(a.as_str())
            } else {
                name == a
            }
        });
        if !allowed {
            count = count.saturating_add(1);
            let h = Hex32(Sha256::digest(name.to_lowercase().as_bytes()).into());
            if !hashes.contains(&h) {
                hashes.push(h);
            }
        }
    }
    ModuleSignal {
        status: if count > 0 {
            Check::Detected
        } else {
            Check::Clear
        },
        count,
        name_hashes: hashes,
    }
}

/// Hashes window titles with `salt` and classifies covering windows.
pub fn overlay_signal(list: &[valkyr_sys::CoveringWindow], salt: &[u8; 32]) -> OverlaySignal {
    let windows: Vec<OverlayWindow> = list
        .iter()
        .map(|w| {
            let mut h = Sha256::new();
            h.update(salt);
            h.update(w.title.as_bytes());
            OverlayWindow {
                title_hash: Hex32(h.finalize().into()),
                topmost: w.topmost,
                layered: w.layered,
                transparent: w.transparent,
                same_process: w.same_process,
            }
        })
        .collect();
    let suspicious = windows
        .iter()
        .any(|w| !w.same_process && w.layered && w.transparent);
    OverlaySignal {
        status: if suspicious {
            Check::Detected
        } else {
            Check::Clear
        },
        windows,
    }
}

/// Number of timed samples taken by [`timing_anomaly`].
pub const TIMING_SAMPLES: usize = 64;

fn workload() -> u64 {
    let mut x: u64 = black_box(0x1234_5678_9abc_def0);
    for i in 0..256u64 {
        x = black_box(x.rotate_left(7) ^ i.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    }
    x
}

/// Times a small fixed workload [`TIMING_SAMPLES`] times and classifies
/// the samples with [`classify_timing`].
pub fn timing_anomaly() -> Check {
    let mut samples = Vec::with_capacity(TIMING_SAMPLES);
    for _ in 0..TIMING_SAMPLES {
        let t = Instant::now();
        black_box(workload());
        samples.push(t.elapsed());
    }
    classify_timing(&samples)
}

/// Conservative classification of workload timings.
///
/// A sample is an outlier when it is above both 1000 times the median and
/// 25 ms. Single stepping or a breakpoint inside the loop produces such
/// stalls; ordinary preemption rarely produces two of them in a row of
/// short samples. `detected` needs at least two outliers, or a total time
/// above 500 ms (every sample slowed down, as under full single stepping).
/// Fewer than 8 samples gives `unsupported`.
pub fn classify_timing(samples: &[Duration]) -> Check {
    if samples.len() < 8 {
        return Check::Unsupported;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let median = sorted[sorted.len() / 2];
    let threshold = median
        .checked_mul(1000)
        .unwrap_or(Duration::MAX)
        .max(Duration::from_millis(25));
    let outliers = samples.iter().filter(|s| **s > threshold).count();
    let total: Duration = samples.iter().sum();
    if outliers >= 2 || total > Duration::from_millis(500) {
        Check::Detected
    } else {
        Check::Clear
    }
}

/// Produces jittered delays so that checks do not run on a predictable
/// period.
#[derive(Debug, Clone)]
pub struct Scheduler {
    base: Duration,
    jitter_percent: u8,
    rng: SplitMix,
}

impl Scheduler {
    /// Creates a scheduler around `base` with up to `jitter_percent`
    /// (clamped to 90) deviation either way, seeded from the OS generator.
    pub fn new(base: Duration, jitter_percent: u8) -> Self {
        Self::with_seed(base, jitter_percent, entropy_u64())
    }

    /// Same as [`Scheduler::new`] with an explicit seed (for tests and
    /// replays).
    pub fn with_seed(base: Duration, jitter_percent: u8, seed: u64) -> Self {
        Scheduler {
            base,
            jitter_percent: jitter_percent.min(90),
            rng: SplitMix::new(seed),
        }
    }

    /// Smallest and largest delay this scheduler can return.
    pub fn bounds(&self) -> (Duration, Duration) {
        let span = self.span_nanos();
        let base = self.base.as_nanos();
        (nanos(base - span), nanos(base + span))
    }

    fn span_nanos(&self) -> u128 {
        self.base.as_nanos() * u128::from(self.jitter_percent) / 100
    }

    /// Next delay, uniformly drawn within [`Scheduler::bounds`].
    pub fn next_delay(&mut self) -> Duration {
        let span = self.span_nanos();
        let base = self.base.as_nanos();
        let offset = u128::from(self.rng.next_u64()) % (2 * span + 1);
        nanos(base - span + offset)
    }

    /// Instant of the next check after `now`.
    pub fn next_after(&mut self, now: Instant) -> Instant {
        now + self.next_delay()
    }
}

fn nanos(n: u128) -> Duration {
    let secs = u64::try_from(n / 1_000_000_000).unwrap_or(u64::MAX);
    Duration::new(secs, (n % 1_000_000_000) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_does_not_panic() {
        let mut c = SignalCollector::new(SignalConfig {
            module_allow_list: Some(vec!["C:/Windows/".into(), "/usr/lib/".into()]),
            overlay_window: Some(0),
            ..SignalConfig::default()
        });
        let s = c.collect();
        assert_ne!(s.debugger, Check::NotChecked);
        assert_ne!(s.timing_anomaly, Check::NotChecked);
        assert_ne!(s.unexpected_modules.status, Check::NotChecked);
        // Handle 0 is not a window: reported as unsupported, not a crash.
        assert_eq!(s.overlay_windows.status, Check::Unsupported);
        assert_ne!(s.code_drift, Check::NotChecked);
        assert!(!s.encode().is_empty());
        let json = serde_json::to_string(&s).unwrap();
        let back: Signals = serde_json::from_str(&json).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn default_config_leaves_opt_in_checks_off() {
        let mut c = SignalCollector::new(SignalConfig::default());
        let s = c.collect();
        assert_eq!(s.unexpected_modules.status, Check::NotChecked);
        assert_eq!(s.overlay_windows.status, Check::NotChecked);
    }

    #[test]
    fn module_matching() {
        let paths = vec![
            "C:\\Games\\Foo\\foo.exe".to_string(),
            "C:\\Windows\\System32\\kernel32.dll".to_string(),
            "C:\\Games\\Foo\\steam_api64.dll".to_string(),
            "D:\\Tools\\Cheat.dll".to_string(),
            "E:\\other\\cheat.dll".to_string(),
        ];
        let allow = vec!["C:\\Windows\\".to_string(), "steam_api64.dll".to_string()];
        let exe = "C:\\Games\\Foo\\foo.exe";
        let s = module_signal(&paths, &allow, Some(exe));
        if cfg!(any(windows, target_os = "macos")) {
            assert_eq!(s.count, 2);
            assert_eq!(s.name_hashes.len(), 1);
            let expect = Hex32(Sha256::digest(b"cheat.dll").into());
            assert_eq!(s.name_hashes[0], expect);
        } else {
            assert_eq!(s.count, 2);
            assert_eq!(s.name_hashes.len(), 1);
        }
        assert_eq!(s.status, Check::Detected);
        let clean = module_signal(&paths[..3], &allow, Some(exe));
        assert_eq!(clean.status, Check::Clear);
        assert_eq!(clean.count, 0);
    }

    #[test]
    fn overlay_titles_are_salted() {
        let w = valkyr_sys::CoveringWindow {
            title: "Secret Title".into(),
            rect: valkyr_sys::WindowRect::default(),
            topmost: true,
            layered: true,
            transparent: true,
            same_process: false,
        };
        let a = overlay_signal(std::slice::from_ref(&w), &[1u8; 32]);
        let b = overlay_signal(std::slice::from_ref(&w), &[2u8; 32]);
        assert_eq!(a.status, Check::Detected);
        assert_ne!(a.windows[0].title_hash, b.windows[0].title_hash);
        let json = serde_json::to_string(&a).unwrap();
        assert!(!json.contains("Secret"));
        let own = valkyr_sys::CoveringWindow {
            same_process: true,
            ..w
        };
        assert_eq!(overlay_signal(&[own], &[0u8; 32]).status, Check::Clear);
    }

    #[test]
    fn timing_classification() {
        let fast = vec![Duration::from_micros(2); 64];
        assert_eq!(classify_timing(&fast), Check::Clear);
        let mut one_spike = fast.clone();
        one_spike[10] = Duration::from_millis(40);
        assert_eq!(classify_timing(&one_spike), Check::Clear);
        let mut two_spikes = one_spike.clone();
        two_spikes[20] = Duration::from_millis(40);
        assert_eq!(classify_timing(&two_spikes), Check::Detected);
        let slow = vec![Duration::from_millis(10); 64];
        assert_eq!(classify_timing(&slow), Check::Detected);
        assert_eq!(classify_timing(&fast[..4]), Check::Unsupported);
        // Real measurement on this machine should not panic.
        let _ = timing_anomaly();
    }

    #[test]
    fn scheduler_jitter_bounds() {
        let mut s = Scheduler::with_seed(Duration::from_secs(10), 20, 42);
        let (lo, hi) = s.bounds();
        assert_eq!(lo, Duration::from_secs(8));
        assert_eq!(hi, Duration::from_secs(12));
        let mut distinct = std::collections::HashSet::new();
        for _ in 0..1000 {
            let d = s.next_delay();
            assert!(d >= lo && d <= hi, "{d:?} out of bounds");
            distinct.insert(d);
        }
        assert!(distinct.len() > 900);
        let now = Instant::now();
        assert!(s.next_after(now) >= now + lo);
        let mut zero = Scheduler::new(Duration::from_millis(5), 0);
        assert_eq!(zero.next_delay(), Duration::from_millis(5));
        let clamped = Scheduler::with_seed(Duration::from_secs(1), 200, 1);
        assert_eq!(clamped.bounds().0, Duration::from_millis(100));
    }

    #[test]
    fn preload_env_runs() {
        let c = preload_env();
        if cfg!(windows) {
            assert_eq!(c, Check::Unsupported);
        } else {
            assert_ne!(c, Check::NotChecked);
        }
    }

    #[test]
    fn raised_excludes_hypervisor() {
        let s = Signals {
            hypervisor: Check::Detected,
            debugger: Check::Detected,
            ..Signals::default()
        };
        assert_eq!(s.raised(), vec!["debugger"]);
    }
}
