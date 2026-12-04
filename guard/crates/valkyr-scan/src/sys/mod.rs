//! Platform probes: the only part of the crate with `unsafe` code.
//!
//! [`SystemProbes`] implements [`crate::Probes`] for the current platform:
//!
//! | Check | Windows | Linux | macOS |
//! |---|---|---|---|
//! | modules, sections | `K32EnumProcessModules`, in memory PE headers | `/proc/self/maps` | `dyld` image list |
//! | own memory reads | `ReadProcessMemory` on self | `/proc/self/mem` | none |
//! | exports, imports | PE tables | none | none |
//! | memory regions | `VirtualQuery` | `/proc/self/maps` | none |
//! | threads | Toolhelp + `NtQueryInformationThread` | none | none |
//! | debug registers | `GetThreadContext` (x86_64) | none | none |
//! | exception observer | first vectored handler, counters only | none | none |
//! | handle holders | `NtQuerySystemInformation` (64) | none | none |
//! | process names | Toolhelp | `/proc/*/comm` | `proc_listallpids` + `proc_name` |
//! | windows | `EnumWindows` (class and styles, never titles) | none | none |
//! | drivers | `K32EnumDeviceDrivers`, driver services | `/proc/modules` | none |
//! | module trust | `WinVerifyTrust`, cache only, no network | none | code signature status |
//! | platform extras | none | tracer, preload, `/proc/<pid>/mem` writers, BPF | preload, injected dylibs, `csops` |

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::SystemProbes;
#[cfg(target_os = "macos")]
pub use macos::SystemProbes;
#[cfg(windows)]
pub use windows::SystemProbes;

/// Probes for platforms without support: every check reports "not
/// available".
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
#[derive(Default)]
pub struct SystemProbes;

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
impl SystemProbes {
    /// Creates the probes.
    pub fn new() -> Self {
        SystemProbes
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
impl crate::Probes for SystemProbes {}

/// Hypervisor vendors that indicate a desktop virtual machine. The
/// Microsoft hypervisor is left out on purpose: it is present on most
/// Windows 11 machines because of virtualization based security.
pub const VM_VENDORS: [&[u8; 12]; 6] = [
    b"VMwareVMware",
    b"VBoxVBoxVBox",
    b"KVMKVMKVM\0\0\0",
    b"TCGTCGTCGTCG",
    b"XenVMMXenVMM",
    b" prl hyperv ",
];

/// Reads the hypervisor vendor (CPUID leaf 0x40000000) when the
/// hypervisor bit is set.
pub fn hypervisor_vendor() -> Option<[u8; 12]> {
    if !valkyr_sys::hypervisor_bit().is_detected() {
        return None;
    }
    #[cfg(target_arch = "x86_64")]
    {
        #[allow(unused_unsafe)]
        // SAFETY: CPUID exists on every x86_64 CPU; leaf 0x40000000 is
        // defined whenever the hypervisor bit is set (checked above) and
        // the instruction has no memory side effects.
        let r = unsafe { core::arch::x86_64::__cpuid(0x4000_0000) };
        let mut v = [0u8; 12];
        v[..4].copy_from_slice(&r.ebx.to_le_bytes());
        v[4..8].copy_from_slice(&r.ecx.to_le_bytes());
        v[8..].copy_from_slice(&r.edx.to_le_bytes());
        Some(v)
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        None
    }
}

/// True when the hypervisor vendor is a desktop virtual machine.
pub fn vm_hint() -> Option<bool> {
    match hypervisor_vendor() {
        Some(v) => Some(VM_VENDORS.iter().any(|k| **k == v)),
        None if valkyr_sys::hypervisor_bit() == valkyr_sys::Probe::Unsupported => None,
        None => Some(false),
    }
}
