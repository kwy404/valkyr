//! Linux implementations. Everything here uses safe `std` file reads of our
//! own `/proc/self` entries.

use crate::maps::parse_line;
use crate::Probe;
use std::fs;
use std::os::unix::fs::FileExt;

pub(crate) fn debugger_present() -> Probe {
    let Ok(status) = fs::read_to_string("/proc/self/status") else {
        return Probe::Unsupported;
    };
    for line in status.lines() {
        if let Some(value) = line.strip_prefix("TracerPid:") {
            return match value.trim().parse::<u64>() {
                Ok(pid) => Probe::from_detected(pid != 0),
                Err(_) => Probe::Unsupported,
            };
        }
    }
    Probe::Unsupported
}

pub(crate) fn own_module_paths() -> Option<Vec<String>> {
    let maps = fs::read_to_string("/proc/self/maps").ok()?;
    let mut out: Vec<String> = Vec::new();
    for line in maps.lines() {
        if let Some(m) = parse_line(line) {
            if m.is_file() && !out.iter().any(|p| p == m.path) {
                out.push(m.path.to_string());
            }
        }
    }
    Some(out)
}

pub(crate) fn own_code_section() -> Option<(usize, Vec<u8>)> {
    let exe = std::env::current_exe().ok()?;
    let exe = exe.to_str()?;
    let maps = fs::read_to_string("/proc/self/maps").ok()?;
    let mapping = maps
        .lines()
        .filter_map(parse_line)
        .find(|m| m.perms == "r-xp" && m.path == exe)?;
    let len = mapping.end - mapping.start;
    let mut buf = vec![0u8; len];
    let mem = fs::File::open("/proc/self/mem").ok()?;
    mem.read_exact_at(&mut buf, mapping.start as u64).ok()?;
    Some((mapping.start, buf))
}
