//! macOS probes (best effort).
//!
//! User mode on macOS can see the game's own image list (`dyld`), library
//! insertion through `DYLD_INSERT_LIBRARIES`, the game's code signature
//! status (`csops`), whether it is traced (`P_TRACED`), and process names
//! for pack matching. It cannot see which process obtained the game's
//! task port (`task_for_pid`): that needs the Endpoint Security client of
//! the kernel tier, see `docs/macos-endpoint-security.md`.

use crate::finding::{local_subject, Finding, Signal};
use crate::model::{file_name, ModuleInfo};
use crate::scanner::Probes;
use std::ffi::{c_char, c_int, c_uint, c_void, CStr};

extern "C" {
    fn _dyld_image_count() -> u32;
    fn _dyld_get_image_name(index: u32) -> *const c_char;
    fn _dyld_get_image_header(index: u32) -> *const c_void;
    fn csops(pid: libc::pid_t, ops: c_uint, useraddr: *mut c_void, usersize: usize) -> c_int;
}

const CS_OPS_STATUS: c_uint = 0;
const CS_VALID: u32 = 0x0000_0001;
const CS_DEBUGGED: u32 = 0x1000_0000;

/// macOS implementation of [`Probes`].
#[derive(Default)]
pub struct SystemProbes;

impl SystemProbes {
    /// Creates the probes.
    pub fn new() -> Self {
        SystemProbes
    }
}

fn images() -> Vec<(u64, String)> {
    let mut out = Vec::new();
    // SAFETY: dyld returns valid pointers for indices below the count; a
    // concurrent unload can make an entry null, which is checked.
    unsafe {
        let n = _dyld_image_count();
        for i in 0..n {
            let name = _dyld_get_image_name(i);
            let header = _dyld_get_image_header(i);
            if name.is_null() || header.is_null() {
                continue;
            }
            out.push((
                header as usize as u64,
                CStr::from_ptr(name).to_string_lossy().into_owned(),
            ));
        }
    }
    out
}

fn bundle_root() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let s = exe.to_string_lossy().into_owned();
    match s.find(".app/") {
        Some(i) => Some(s[..i + 5].to_string()),
        None => exe.parent().map(|p| p.to_string_lossy().into_owned()),
    }
}

impl Probes for SystemProbes {
    fn modules(&mut self) -> Option<Vec<ModuleInfo>> {
        let out: Vec<ModuleInfo> = images()
            .into_iter()
            .map(|(base, path)| ModuleInfo {
                base,
                size: 0,
                name: file_name(&path),
                path,
            })
            .collect();
        (!out.is_empty()).then_some(out)
    }

    fn process_names(&mut self) -> Option<Vec<(u32, String)>> {
        let mut pids = vec![0 as libc::pid_t; 8192];
        // SAFETY: buffer of pids with its byte size.
        let n = unsafe {
            libc::proc_listallpids(
                pids.as_mut_ptr().cast(),
                (pids.len() * std::mem::size_of::<libc::pid_t>()) as c_int,
            )
        };
        if n <= 0 {
            return None;
        }
        let mut out = Vec::new();
        for pid in pids.iter().take(n as usize) {
            let mut name = [0u8; 256];
            // SAFETY: name buffer with its length.
            let len = unsafe { libc::proc_name(*pid, name.as_mut_ptr().cast(), name.len() as u32) };
            if len > 0 {
                out.push((
                    *pid as u32,
                    String::from_utf8_lossy(&name[..len as usize]).to_ascii_lowercase(),
                ));
            }
        }
        Some(out)
    }

    fn debugger(&mut self) -> Option<bool> {
        match valkyr_sys::debugger_present() {
            valkyr_sys::Probe::Unsupported => None,
            p => Some(p.is_detected()),
        }
    }

    fn vm_hint(&mut self) -> Option<bool> {
        super::vm_hint()
    }

    fn platform(&mut self, salt: &[u8; 32]) -> Vec<Finding> {
        let mut out = Vec::new();
        if std::env::var_os("DYLD_INSERT_LIBRARIES").is_some_and(|v| !v.is_empty()) {
            out.push(Finding::new(Signal::Preload).with("dyld_insert_libraries", 1.0, "bool"));
        }
        let root = bundle_root();
        for (_, path) in images() {
            let system = ["/System/", "/usr/lib/", "/Library/Apple/"]
                .iter()
                .any(|p| path.starts_with(p));
            let bundled = root.as_deref().is_some_and(|r| path.starts_with(r));
            if !system && !bundled {
                out.push(
                    Finding::new(Signal::SuspiciousModulePath)
                        .subject(local_subject(salt, "module", &file_name(&path)))
                        .with("outside_app_bundle", 1.0, "bool"),
                );
            }
        }
        let mut flags: u32 = 0;
        // SAFETY: CS_OPS_STATUS writes one u32 into the buffer given.
        let r = unsafe {
            csops(
                std::process::id() as libc::pid_t,
                CS_OPS_STATUS,
                (&mut flags as *mut u32).cast(),
                std::mem::size_of::<u32>(),
            )
        };
        if r == 0 && (flags & CS_VALID == 0 || flags & CS_DEBUGGED != 0) {
            out.push(
                Finding::new(Signal::CodeSignatureInvalid)
                    .with("cs_valid", (flags & CS_VALID != 0) as u8 as f64, "bool")
                    .with(
                        "cs_debugged",
                        (flags & CS_DEBUGGED != 0) as u8 as f64,
                        "bool",
                    ),
            );
        }
        out
    }
}
