//! Processes that hold a handle to the game with memory access rights.
//!
//! External memory tools (Cheat Engine, trainers, external cheats) open
//! the game with `PROCESS_VM_READ` and friends. Windows publishes every
//! open handle in the system handle table; the probe reads it, keeps only
//! the entries that point at the game's own process object, and this
//! module filters those down to the ones with memory rights held by other
//! processes. The kernel sensor (tier 3) goes further and strips those
//! rights when the handle is opened.
//!
//! Some system processes legitimately hold full handles to every process
//! (`csrss.exe`, `lsass.exe`, security software). The pack lists benign
//! holders by file name; a holder that is neither benign nor a known tool
//! becomes a low weight signal with a salted name hash only.

/// `PROCESS_VM_OPERATION`.
pub const VM_OPERATION: u32 = 0x0008;
/// `PROCESS_VM_READ`.
pub const VM_READ: u32 = 0x0010;
/// `PROCESS_VM_WRITE`.
pub const VM_WRITE: u32 = 0x0020;
/// `PROCESS_CREATE_THREAD`.
pub const CREATE_THREAD: u32 = 0x0002;
/// Rights that let a holder read, write or run code in the game.
pub const MEMORY_RIGHTS: u32 = VM_OPERATION | VM_READ | VM_WRITE | CREATE_THREAD;

/// One handle table entry that refers to the game process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandleEntry {
    /// Process holding the handle.
    pub owner_pid: u32,
    /// Granted access mask.
    pub access: u32,
}

/// A process holding memory rights to the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Holder {
    /// Holder process id.
    pub pid: u32,
    /// Union of the memory rights over all its handles.
    pub rights: u32,
    /// Number of such handles.
    pub handles: u32,
}

impl Holder {
    /// The holder can write memory or start threads (more serious than
    /// reading).
    pub fn can_write(&self) -> bool {
        self.rights & (VM_WRITE | CREATE_THREAD) != 0
    }
}

/// Filters entries to other processes with memory rights, merged per pid.
/// `self_pid` and pids in `skip` (System, the game's own helpers) are
/// ignored.
pub fn holders(entries: &[HandleEntry], self_pid: u32, skip: &[u32]) -> Vec<Holder> {
    let mut out: Vec<Holder> = Vec::new();
    for e in entries {
        let rights = e.access & MEMORY_RIGHTS;
        if rights == 0
            || e.owner_pid == self_pid
            || e.owner_pid == 0
            || e.owner_pid == 4
            || skip.contains(&e.owner_pid)
        {
            continue;
        }
        match out.iter_mut().find(|h| h.pid == e.owner_pid) {
            Some(h) => {
                h.rights |= rights;
                h.handles += 1;
            }
            None => out.push(Holder {
                pid: e.owner_pid,
                rights,
                handles: 1,
            }),
        }
    }
    out.sort_by_key(|h| h.pid);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_and_merges() {
        let e = |owner_pid, access| HandleEntry { owner_pid, access };
        let list = [
            e(100, 0x1fffff), // self
            e(4, 0x1fffff),   // System
            e(200, 0x1000),   // query limited only
            e(300, VM_READ),  // reader
            e(300, VM_WRITE), // same holder, second handle
            e(400, VM_READ),  // skipped helper
            e(500, CREATE_THREAD),
        ];
        let h = holders(&list, 100, &[400]);
        assert_eq!(h.len(), 2);
        assert_eq!(
            h[0],
            Holder {
                pid: 300,
                rights: VM_READ | VM_WRITE,
                handles: 2
            }
        );
        assert!(h[0].can_write());
        assert!(h[1].can_write());
        assert!(!Holder {
            pid: 1,
            rights: VM_READ,
            handles: 1
        }
        .can_write());
    }
}
