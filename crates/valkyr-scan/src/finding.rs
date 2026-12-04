//! Typed findings: what the scanner saw, with the evidence behind it.
//!
//! A finding is never a verdict. Each [`Signal`] has a stable rule id, a
//! default weight and a severity cap that the server side verifier
//! enforces, so no single client signal can outweigh the server's own
//! evidence in the trust model.

use serde::{Deserialize, Serialize};

/// Every kind of signal the scanner can raise.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Signal {
    /// A hashed code section of a watched module changed after load.
    CodeModified,
    /// A hashed read only data section changed after load.
    ReadOnlyDataModified,
    /// The scanner's own code changed (self integrity).
    ScannerTampered,
    /// The first bytes of an exported function redirect execution.
    InlineHook,
    /// An import address table slot points outside every module, or
    /// changed after load.
    ImportPatched,
    /// An export table entry points outside its module, or changed.
    ExportPatched,
    /// A hardware breakpoint is armed on a game thread.
    HardwareBreakpoint,
    /// Single step, guard page or breakpoint exceptions the game did not
    /// raise (typical of exception based hooks).
    UnexpectedException,
    /// A module without a valid signature that the studio did not allow.
    UnsignedModule,
    /// A module loaded from a temporary or download folder.
    SuspiciousModulePath,
    /// Executable private memory that starts with a PE image header.
    ManualMappedImage,
    /// Executable memory not backed by any loaded image.
    UnbackedExecutable,
    /// A pack byte pattern matched inside the game process.
    PatternMatch,
    /// A thread whose start address is outside every module.
    ForeignThread,
    /// A thread that started directly at a library loading routine.
    LoadLibraryThread,
    /// Another process holds a handle with memory read or write rights to
    /// the game.
    MemoryHandleHolder,
    /// A process matching a known cheat tool is running.
    KnownTool,
    /// A window matching a known cheat tool is open.
    KnownToolWindow,
    /// A driver matching a known cheat tool or a known abused driver is
    /// loaded.
    KnownDriver,
    /// A debugger is attached to the game.
    DebuggerAttached,
    /// A transparent, click through window from another process covers the
    /// game.
    Overlay,
    /// A high share of input events carry the injected flag.
    SyntheticInput,
    /// The machine looks like a virtual machine or sandbox. Low weight hint.
    VirtualMachine,
    /// A library preload mechanism is in use (Linux `LD_PRELOAD`, macOS
    /// `DYLD_INSERT_LIBRARIES`).
    Preload,
    /// The game is being traced (Linux `ptrace`).
    Tracer,
    /// Another process has the game's `/proc/<pid>/mem` open for writing.
    ProcMemWriter,
    /// BPF programs were loaded while the game was running.
    BpfProgram,
    /// The game's code signature is no longer valid (macOS).
    CodeSignatureInvalid,
    /// The signature pack is missing or expired.
    PackStale,
}

/// Every signal, in a stable order.
pub const ALL: [Signal; 29] = [
    Signal::CodeModified,
    Signal::ReadOnlyDataModified,
    Signal::ScannerTampered,
    Signal::InlineHook,
    Signal::ImportPatched,
    Signal::ExportPatched,
    Signal::HardwareBreakpoint,
    Signal::UnexpectedException,
    Signal::UnsignedModule,
    Signal::SuspiciousModulePath,
    Signal::ManualMappedImage,
    Signal::UnbackedExecutable,
    Signal::PatternMatch,
    Signal::ForeignThread,
    Signal::LoadLibraryThread,
    Signal::MemoryHandleHolder,
    Signal::KnownTool,
    Signal::KnownToolWindow,
    Signal::KnownDriver,
    Signal::DebuggerAttached,
    Signal::Overlay,
    Signal::SyntheticInput,
    Signal::VirtualMachine,
    Signal::Preload,
    Signal::Tracer,
    Signal::ProcMemWriter,
    Signal::BpfProgram,
    Signal::CodeSignatureInvalid,
    Signal::PackStale,
];

impl Signal {
    /// Stable rule id used in `valkyr_core` flags.
    pub fn rule(self) -> &'static str {
        match self {
            Signal::CodeModified => "client.scan.code_modified",
            Signal::ReadOnlyDataModified => "client.scan.rodata_modified",
            Signal::ScannerTampered => "client.scan.scanner_tampered",
            Signal::InlineHook => "client.scan.inline_hook",
            Signal::ImportPatched => "client.scan.import_patched",
            Signal::ExportPatched => "client.scan.export_patched",
            Signal::HardwareBreakpoint => "client.scan.hardware_breakpoint",
            Signal::UnexpectedException => "client.scan.unexpected_exception",
            Signal::UnsignedModule => "client.scan.unsigned_module",
            Signal::SuspiciousModulePath => "client.scan.suspicious_module_path",
            Signal::ManualMappedImage => "client.scan.manual_mapped_image",
            Signal::UnbackedExecutable => "client.scan.unbacked_executable",
            Signal::PatternMatch => "client.scan.pattern_match",
            Signal::ForeignThread => "client.scan.foreign_thread",
            Signal::LoadLibraryThread => "client.scan.loadlibrary_thread",
            Signal::MemoryHandleHolder => "client.scan.memory_handle_holder",
            Signal::KnownTool => "client.scan.known_tool",
            Signal::KnownToolWindow => "client.scan.known_tool_window",
            Signal::KnownDriver => "client.scan.known_driver",
            Signal::DebuggerAttached => "client.scan.debugger_attached",
            Signal::Overlay => "client.scan.overlay",
            Signal::SyntheticInput => "client.scan.synthetic_input",
            Signal::VirtualMachine => "client.scan.virtual_machine",
            Signal::Preload => "client.scan.preload",
            Signal::Tracer => "client.scan.tracer",
            Signal::ProcMemWriter => "client.scan.proc_mem_writer",
            Signal::BpfProgram => "client.scan.bpf_program",
            Signal::CodeSignatureInvalid => "client.scan.code_signature_invalid",
            Signal::PackStale => "client.scan.pack_stale",
        }
    }

    /// Default weight in 0..1 when the pack does not give one.
    pub fn default_weight(self) -> f64 {
        match self {
            Signal::CodeModified | Signal::ScannerTampered | Signal::LoadLibraryThread => 0.5,
            Signal::ManualMappedImage
            | Signal::KnownTool
            | Signal::KnownDriver
            | Signal::PatternMatch => 0.5,
            Signal::InlineHook
            | Signal::ImportPatched
            | Signal::ExportPatched
            | Signal::ProcMemWriter => 0.45,
            Signal::ReadOnlyDataModified
            | Signal::HardwareBreakpoint
            | Signal::DebuggerAttached => 0.4,
            Signal::ForeignThread | Signal::Tracer | Signal::CodeSignatureInvalid => 0.35,
            Signal::KnownToolWindow | Signal::SyntheticInput => 0.3,
            Signal::MemoryHandleHolder | Signal::UnexpectedException | Signal::Overlay => 0.2,
            Signal::UnsignedModule | Signal::SuspiciousModulePath | Signal::Preload => 0.15,
            Signal::UnbackedExecutable | Signal::BpfProgram => 0.1,
            Signal::PackStale => 0.05,
            Signal::VirtualMachine => 0.02,
        }
    }

    /// The highest severity the server accepts for this signal, whatever
    /// weight the client claims. Client evidence alone never reaches the
    /// range where a policy would act without other evidence.
    pub fn severity_cap(self) -> f64 {
        match self {
            Signal::VirtualMachine => 0.02,
            Signal::PackStale => 0.05,
            Signal::UnbackedExecutable | Signal::BpfProgram => 0.2,
            Signal::UnsignedModule
            | Signal::SuspiciousModulePath
            | Signal::Preload
            | Signal::Overlay => 0.3,
            Signal::MemoryHandleHolder | Signal::UnexpectedException => 0.35,
            _ => 0.6,
        }
    }
}

/// One number behind a finding.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    /// What was measured.
    pub name: String,
    /// The value.
    pub value: f64,
    /// Unit of the value.
    pub unit: String,
}

/// A finding, as streamed to the server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    /// Kind of signal.
    pub signal: Signal,
    /// Weight in 0..1 (the server caps it, see [`Signal::severity_cap`]).
    pub weight: f64,
    /// What the finding is about: a pack entry id such as
    /// `tool.cheat_engine`, or a salted per session hash of a local name.
    /// Never a path, title or plain process name that is not in the pack.
    pub subject: Option<String>,
    /// The numbers behind the finding.
    pub evidence: Vec<Item>,
    /// Milliseconds since the stream started.
    pub at_ms: u64,
}

impl Finding {
    /// A finding with the signal's default weight.
    pub fn new(signal: Signal) -> Self {
        Finding {
            signal,
            weight: signal.default_weight(),
            subject: None,
            evidence: Vec::new(),
            at_ms: 0,
        }
    }

    /// Sets the weight, clamped to 0..1 (non finite becomes the default).
    pub fn weight(mut self, w: f64) -> Self {
        self.weight = if w.is_finite() {
            w.clamp(0.0, 1.0)
        } else {
            self.signal.default_weight()
        };
        self
    }

    /// Sets the subject.
    pub fn subject(mut self, s: impl Into<String>) -> Self {
        self.subject = Some(s.into());
        self
    }

    /// Adds one evidence item.
    pub fn with(mut self, name: &str, value: f64, unit: &str) -> Self {
        self.evidence.push(Item {
            name: name.into(),
            value,
            unit: unit.into(),
        });
        self
    }

    /// Key used to report a finding once per session instead of every pass.
    pub fn dedupe_key(&self) -> (Signal, Option<String>) {
        (self.signal, self.subject.clone())
    }
}

/// Salted per session hash of a local name (module, process, window
/// class), so the server can count repeats within a session without
/// learning the name. 16 bytes as hex.
pub fn local_subject(salt: &[u8; 32], kind: &str, name: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"valkyr-scan-subject-v1\0");
    h.update(salt);
    h.update(kind.as_bytes());
    h.update([0]);
    h.update(name.to_ascii_lowercase().as_bytes());
    let d = h.finalize();
    format!("h:{}", crate::hex::encode(&d[..16]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn rules_are_unique_and_namespaced() {
        let rules: HashSet<&str> = ALL.iter().map(|s| s.rule()).collect();
        assert_eq!(rules.len(), ALL.len());
        assert!(rules.iter().all(|r| r.starts_with("client.scan.")));
    }

    #[test]
    fn weights_respect_caps() {
        for s in ALL {
            assert!(s.default_weight() <= s.severity_cap(), "{s:?}");
            assert!(s.severity_cap() <= 0.6);
        }
        assert!(Signal::VirtualMachine.severity_cap() <= 0.02);
    }

    #[test]
    fn builder_clamps() {
        let f = Finding::new(Signal::KnownTool)
            .weight(7.0)
            .subject("tool.x")
            .with("pid", 4.0, "id");
        assert_eq!(f.weight, 1.0);
        assert_eq!(Finding::new(Signal::KnownTool).weight(f64::NAN).weight, 0.5);
        assert_eq!(f.dedupe_key(), (Signal::KnownTool, Some("tool.x".into())));
    }

    #[test]
    fn subjects_are_salted_and_case_insensitive() {
        let a = local_subject(&[1; 32], "module", "Evil.dll");
        assert_eq!(a, local_subject(&[1; 32], "module", "evil.dll"));
        assert_ne!(a, local_subject(&[2; 32], "module", "evil.dll"));
        assert_ne!(a, local_subject(&[1; 32], "process", "evil.dll"));
        assert!(a.starts_with("h:") && a.len() == 34);
    }

    #[test]
    fn serde_names() {
        let s = serde_json::to_string(&Signal::LoadLibraryThread).unwrap();
        assert_eq!(s, "\"load_library_thread\"");
    }
}
