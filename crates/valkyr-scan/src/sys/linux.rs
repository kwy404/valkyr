//! Linux probes (best effort).
//!
//! What user mode can see on Linux: the game's own mappings and memory
//! (`/proc/self/maps`, `/proc/self/mem`), whether something traces it
//! (`TracerPid`), preload mechanisms, which other processes hold the
//! game's `/proc/<pid>/mem` open (only for processes of the same user,
//! by reading their file descriptor links, never their contents), process
//! names for pack matching, kernel module names, and the number of loaded
//! BPF programs when the game runs with the privilege to ask.
//! `process_vm_readv` and `ptrace` attempts from other processes are only
//! visible to the kernel sensor (tier 3, eBPF).

use crate::finding::{local_subject, Finding, Signal};
use crate::memory::{Backing, Region};
use crate::model::{file_name, ModuleInfo, Section};
use crate::scanner::Probes;
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::FileExt;

/// Linux implementation of [`Probes`].
#[derive(Default)]
pub struct SystemProbes {
    mem: Option<fs::File>,
    bpf_baseline: Option<usize>,
}

struct Map {
    start: u64,
    end: u64,
    perms: String,
    path: String,
}

fn maps() -> Vec<Map> {
    let Ok(text) = fs::read_to_string("/proc/self/maps") else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_ascii_whitespace();
            let range = it.next()?;
            let perms = it.next()?.to_string();
            let _off = it.next()?;
            let _dev = it.next()?;
            let _inode = it.next()?;
            let path = it.collect::<Vec<_>>().join(" ");
            let (a, b) = range.split_once('-')?;
            Some(Map {
                start: u64::from_str_radix(a, 16).ok()?,
                end: u64::from_str_radix(b, 16).ok()?,
                perms,
                path,
            })
        })
        .collect()
}

fn is_file(path: &str) -> bool {
    path.starts_with('/') && !path.starts_with("/memfd:") && !path.ends_with(" (deleted)")
}

impl SystemProbes {
    /// Creates the probes.
    pub fn new() -> Self {
        SystemProbes {
            mem: fs::File::open("/proc/self/mem").ok(),
            bpf_baseline: None,
        }
    }

    fn bpf_program_count() -> Option<usize> {
        // BPF_PROG_GET_NEXT_ID walks the loaded program ids. Without
        // CAP_SYS_ADMIN (or CAP_BPF) the kernel answers EPERM: unsupported.
        const BPF_PROG_GET_NEXT_ID: libc::c_long = 11;
        #[repr(C)]
        struct Attr {
            start_id: u32,
            next_id: u32,
            open_flags: u32,
        }
        let mut count = 0usize;
        let mut id = 0u32;
        loop {
            let mut attr = Attr {
                start_id: id,
                next_id: 0,
                open_flags: 0,
            };
            // SAFETY: the bpf syscall reads and writes `attr`, whose size
            // is passed; the struct matches the kernel's layout for this
            // command.
            let r = unsafe {
                libc::syscall(
                    libc::SYS_bpf,
                    BPF_PROG_GET_NEXT_ID,
                    &mut attr as *mut Attr,
                    std::mem::size_of::<Attr>() as libc::c_uint,
                )
            };
            if r != 0 {
                let err = std::io::Error::last_os_error().raw_os_error();
                return if err == Some(libc::ENOENT) {
                    Some(count)
                } else {
                    None
                };
            }
            count += 1;
            id = attr.next_id;
            if count > 100_000 {
                return Some(count);
            }
        }
    }
}

impl Probes for SystemProbes {
    fn modules(&mut self) -> Option<Vec<ModuleInfo>> {
        let mut by_path: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        for m in maps().into_iter().filter(|m| is_file(&m.path)) {
            let e = by_path.entry(m.path.clone()).or_insert((m.start, m.end));
            e.0 = e.0.min(m.start);
            e.1 = e.1.max(m.end);
        }
        let out: Vec<ModuleInfo> = by_path
            .into_iter()
            .map(|(path, (a, b))| ModuleInfo {
                base: a,
                size: b - a,
                name: file_name(&path),
                path,
            })
            .collect();
        (!out.is_empty()).then_some(out)
    }

    fn read(&mut self, addr: u64, len: usize) -> Option<Vec<u8>> {
        if len == 0 || len > 64 << 20 {
            return None;
        }
        let f = self.mem.as_ref()?;
        let mut buf = vec![0u8; len];
        f.read_exact_at(&mut buf, addr).ok()?;
        Some(buf)
    }

    fn sections(&mut self, m: &ModuleInfo) -> Option<Vec<Section>> {
        let out: Vec<Section> = maps()
            .into_iter()
            .filter(|x| x.path == m.path && x.perms.starts_with('r'))
            .enumerate()
            .map(|(i, x)| Section {
                name: format!("seg{i}"),
                addr: x.start,
                len: x.end - x.start,
                exec: x.perms.as_bytes().get(2) == Some(&b'x'),
                write: x.perms.as_bytes().get(1) == Some(&b'w'),
            })
            .collect();
        Some(out)
    }

    fn regions(&mut self) -> Option<Vec<Region>> {
        Some(
            maps()
                .into_iter()
                .map(|m| {
                    let b = m.perms.as_bytes();
                    let backing =
                        if is_file(&m.path) || m.path == "[vdso]" || m.path == "[vsyscall]" {
                            Backing::Image
                        } else if m.path.starts_with("/memfd:") || m.path.ends_with(" (deleted)") {
                            Backing::Mapped
                        } else {
                            Backing::Private
                        };
                    Region {
                        base: m.start,
                        size: m.end - m.start,
                        backing,
                        exec: b.get(2) == Some(&b'x'),
                        write: b.get(1) == Some(&b'w'),
                    }
                })
                .collect(),
        )
    }

    fn process_names(&mut self) -> Option<Vec<(u32, String)>> {
        let mut out = Vec::new();
        for e in fs::read_dir("/proc").ok()?.flatten() {
            let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else {
                continue;
            };
            // argv[0] is world readable and not truncated like `comm`.
            let name = fs::read(format!("/proc/{pid}/cmdline"))
                .ok()
                .and_then(|c| {
                    c.split(|b| *b == 0)
                        .next()
                        .map(|a| String::from_utf8_lossy(a).into_owned())
                })
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    fs::read_to_string(format!("/proc/{pid}/comm"))
                        .ok()
                        .map(|s| s.trim().to_string())
                });
            if let Some(n) = name {
                out.push((pid, file_name(&n)));
            }
        }
        Some(out)
    }

    fn drivers(&mut self) -> Option<Vec<String>> {
        let text = fs::read_to_string("/proc/modules").ok()?;
        let mut out = Vec::new();
        for l in text.lines() {
            if let Some(n) = l.split_ascii_whitespace().next() {
                out.push(n.to_ascii_lowercase());
                out.push(format!("{}.ko", n.to_ascii_lowercase()));
            }
        }
        Some(out)
    }

    fn vm_hint(&mut self) -> Option<bool> {
        super::vm_hint()
    }

    fn platform(&mut self, salt: &[u8; 32]) -> Vec<Finding> {
        let mut out = Vec::new();
        let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
        let tracer = status
            .lines()
            .find_map(|l| l.strip_prefix("TracerPid:"))
            .and_then(|v| v.trim().parse::<u32>().ok())
            .unwrap_or(0);
        if tracer != 0 {
            let name = fs::read_to_string(format!("/proc/{tracer}/comm")).unwrap_or_default();
            out.push(Finding::new(Signal::Tracer).subject(local_subject(
                salt,
                "process",
                name.trim(),
            )));
        }
        let env = std::env::var_os("LD_PRELOAD").is_some_and(|v| !v.is_empty());
        let file = fs::read_to_string("/etc/ld.so.preload").is_ok_and(|s| {
            s.lines()
                .any(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        });
        if env || file {
            out.push(
                Finding::new(Signal::Preload)
                    .with("ld_preload_env", env as u8 as f64, "bool")
                    .with("ld_so_preload_file", file as u8 as f64, "bool"),
            );
        }
        // Other processes holding our memory file open.
        let me = std::process::id();
        let target = format!("/proc/{me}/mem");
        if let Ok(dir) = fs::read_dir("/proc") {
            for e in dir.flatten() {
                let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else {
                    continue;
                };
                if pid == me {
                    continue;
                }
                let Ok(fds) = fs::read_dir(format!("/proc/{pid}/fd")) else {
                    continue;
                };
                for fd in fds.flatten() {
                    let Ok(link) = fs::read_link(fd.path()) else {
                        continue;
                    };
                    if link.to_str() != Some(target.as_str()) {
                        continue;
                    }
                    let flags = fs::read_to_string(format!(
                        "/proc/{pid}/fdinfo/{}",
                        fd.file_name().to_string_lossy()
                    ))
                    .ok()
                    .and_then(|s| {
                        s.lines()
                            .find_map(|l| l.strip_prefix("flags:"))
                            .map(|v| v.trim().to_string())
                    })
                    .and_then(|v| u32::from_str_radix(&v, 8).ok())
                    .unwrap_or(0);
                    let writes = flags & 0b11 != 0;
                    let name = fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
                    let signal = if writes {
                        Signal::ProcMemWriter
                    } else {
                        Signal::MemoryHandleHolder
                    };
                    out.push(
                        Finding::new(signal)
                            .subject(local_subject(salt, "process", name.trim()))
                            .with("can_write", writes as u8 as f64, "bool"),
                    );
                }
            }
        }
        if let Some(n) = Self::bpf_program_count() {
            let base = *self.bpf_baseline.get_or_insert(n);
            if n > base {
                out.push(Finding::new(Signal::BpfProgram).with(
                    "new_programs",
                    (n - base) as f64,
                    "count",
                ));
            }
        }
        out
    }
}
