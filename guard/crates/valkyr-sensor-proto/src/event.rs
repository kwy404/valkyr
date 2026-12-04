//! The fixed size event recorded by sensor callbacks.
//!
//! An [`Event`] is `Copy`, has no pointers and a bounded name buffer, so a
//! callback can record one into a preallocated [`crate::ring::Ring`] with a
//! single copy. The name (an opener's image file name or a driver file
//! name) is only kept inside the sensor; it is replaced by a salted hash in
//! [`crate::batch`] before anything leaves the kernel.

/// UTF-16 code units kept from a file name. Longer names are truncated;
/// the truncation is visible in the hash, never in clear text.
pub const NAME_CAP: usize = 32;

/// What happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EventKind {
    /// The agent armed the sensor for a game.
    Armed = 1,
    /// The agent disarmed the sensor, or it disarmed itself.
    Disarmed = 2,
    /// The protected game process exited; the sensor disarms itself.
    GameExited = 3,
    /// An untrusted process opened the game and rights were stripped.
    /// `detail` is 0 for a process handle, 1 for a thread handle.
    HandleStripped = 4,
    /// Another process created a thread inside the game.
    RemoteThread = 5,
    /// A kernel driver loaded while the game ran. `detail` holds the
    /// [`crate::image::ImageVerdict`].
    DriverLoad = 6,
    /// Linux: ptrace attach to the game. `detail` 1 when blocked.
    PtraceAttach = 7,
    /// Linux: `process_vm_readv` on the game. `detail` 1 when blocked.
    VmRead = 8,
    /// Linux: `process_vm_writev` on the game. `detail` 1 when blocked.
    VmWrite = 9,
    /// macOS: `task_for_pid` style access to the game. `detail` 1 when
    /// denied.
    TaskPort = 10,
}

impl EventKind {
    /// Parses the wire byte.
    pub fn from_u8(v: u8) -> Option<EventKind> {
        Some(match v {
            1 => EventKind::Armed,
            2 => EventKind::Disarmed,
            3 => EventKind::GameExited,
            4 => EventKind::HandleStripped,
            5 => EventKind::RemoteThread,
            6 => EventKind::DriverLoad,
            7 => EventKind::PtraceAttach,
            8 => EventKind::VmRead,
            9 => EventKind::VmWrite,
            10 => EventKind::TaskPort,
            _ => return None,
        })
    }

    /// Stable lower case name used in logs and the dashboard.
    pub fn name(self) -> &'static str {
        match self {
            EventKind::Armed => "armed",
            EventKind::Disarmed => "disarmed",
            EventKind::GameExited => "game_exited",
            EventKind::HandleStripped => "handle_stripped",
            EventKind::RemoteThread => "remote_thread",
            EventKind::DriverLoad => "driver_load",
            EventKind::PtraceAttach => "ptrace_attach",
            EventKind::VmRead => "vm_read",
            EventKind::VmWrite => "vm_write",
            EventKind::TaskPort => "task_port",
        }
    }
}

/// One sensor observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// What happened.
    pub kind: EventKind,
    /// Kind specific detail byte.
    pub detail: u8,
    /// Sensor clock (Windows: interrupt time in 100 ns units; Linux:
    /// `bpf_ktime_get_ns`). Only differences are meaningful.
    pub time: u64,
    /// The protected game.
    pub target_pid: u32,
    /// The process that acted on it (0 when not applicable).
    pub actor_pid: u32,
    /// Rights the actor asked for (handle events).
    pub desired: u32,
    /// Rights that were removed (handle events).
    pub stripped: u32,
    /// Number of valid code units in `name`.
    pub name_len: u8,
    /// File name of the actor image or the loaded driver.
    pub name: [u16; NAME_CAP],
}

impl Event {
    /// Creates an event without a name.
    pub const fn new(kind: EventKind, time: u64, target_pid: u32, actor_pid: u32) -> Event {
        Event {
            kind,
            detail: 0,
            time,
            target_pid,
            actor_pid,
            desired: 0,
            stripped: 0,
            name_len: 0,
            name: [0; NAME_CAP],
        }
    }

    /// Copies up to [`NAME_CAP`] code units of `name`.
    pub fn with_name(mut self, name: &[u16]) -> Event {
        let n = name.len().min(NAME_CAP);
        self.name[..n].copy_from_slice(&name[..n]);
        self.name_len = n as u8;
        self
    }

    /// Copies an ASCII or UTF-8 name (used by the Linux and macOS sensors,
    /// whose kernels give `comm` or paths as bytes).
    pub fn with_name_bytes(mut self, name: &[u8]) -> Event {
        let n = name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(name.len())
            .min(NAME_CAP);
        for (dst, &b) in self.name.iter_mut().zip(&name[..n]) {
            *dst = u16::from(b);
        }
        self.name_len = n as u8;
        self
    }

    /// The valid part of the name.
    pub fn name(&self) -> &[u16] {
        &self.name[..usize::from(self.name_len).min(NAME_CAP)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_roundtrip() {
        for v in 0..=255u8 {
            if let Some(k) = EventKind::from_u8(v) {
                assert_eq!(k as u8, v);
                assert!(!k.name().is_empty());
            }
        }
        assert!(EventKind::from_u8(0).is_none());
        assert!(EventKind::from_u8(11).is_none());
    }

    #[test]
    fn names_are_truncated() {
        let long = [b'a' as u16; 100];
        let e = Event::new(EventKind::DriverLoad, 1, 2, 3).with_name(&long);
        assert_eq!(e.name().len(), NAME_CAP);
        let b = Event::new(EventKind::VmRead, 1, 2, 3).with_name_bytes(b"cheat\0garbage");
        assert_eq!(b.name(), &[99, 104, 101, 97, 116]);
    }
}
