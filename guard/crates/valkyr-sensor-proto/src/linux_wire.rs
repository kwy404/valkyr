//! Event layout written by the Linux eBPF programs into their ring buffer.
//!
//! The eBPF crate (`valkyr-guard-ebpf`) declares the same `#[repr(C)]`
//! struct; this module parses it without `unsafe` on the agent side. The
//! layout is 40 bytes, little endian:
//!
//! | Offset | Size | Field |
//! |---|---|---|
//! | 0 | 1 | kind: 7 ptrace, 8 vm read, 9 vm write |
//! | 1 | 1 | 1 when the LSM program denied the access |
//! | 2 | 2 | zero |
//! | 4 | 4 | target tgid (the game) |
//! | 8 | 4 | actor tgid |
//! | 12 | 4 | zero |
//! | 16 | 8 | `bpf_ktime_get_ns` |
//! | 24 | 16 | actor `comm`, NUL padded |

use crate::event::{Event, EventKind};
use crate::{ProtoError, Reader};

/// Size of one ring buffer entry.
pub const LINUX_EVENT_LEN: usize = 40;

/// Parses one ring buffer entry into an [`Event`].
pub fn parse(buf: &[u8]) -> Result<Event, ProtoError> {
    if buf.len() != LINUX_EVENT_LEN {
        return Err(ProtoError::Truncated);
    }
    let mut r = Reader::new(buf);
    let kind = match EventKind::from_u8(r.u8()?) {
        Some(k @ (EventKind::PtraceAttach | EventKind::VmRead | EventKind::VmWrite)) => k,
        _ => return Err(ProtoError::BadField),
    };
    let blocked = r.u8()?;
    if blocked > 1 || r.u16()? != 0 {
        return Err(ProtoError::BadField);
    }
    let target = r.u32()?;
    let actor = r.u32()?;
    if r.u32()? != 0 {
        return Err(ProtoError::BadField);
    }
    let time = r.u64()?;
    let comm = r.array::<16>()?;
    r.finish()?;
    let mut e = Event::new(kind, time, target, actor).with_name_bytes(&comm);
    e.detail = blocked;
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(kind: u8, blocked: u8) -> [u8; LINUX_EVENT_LEN] {
        let mut b = [0u8; LINUX_EVENT_LEN];
        b[0] = kind;
        b[1] = blocked;
        b[4..8].copy_from_slice(&100u32.to_le_bytes());
        b[8..12].copy_from_slice(&200u32.to_le_bytes());
        b[16..24].copy_from_slice(&5u64.to_le_bytes());
        b[24..28].copy_from_slice(b"gdb\0");
        b
    }

    #[test]
    fn parses_valid_entries() {
        let e = parse(&raw(7, 1)).unwrap();
        assert_eq!(e.kind, EventKind::PtraceAttach);
        assert_eq!(
            (e.detail, e.target_pid, e.actor_pid, e.time),
            (1, 100, 200, 5)
        );
        assert_eq!(e.name(), &[103, 100, 98]);
    }

    #[test]
    fn rejects_bad_entries() {
        assert!(parse(&raw(4, 0)).is_err());
        assert!(parse(&raw(8, 2)).is_err());
        assert!(parse(&raw(8, 0)[..39]).is_err());
        let mut b = raw(9, 0);
        b[2] = 1;
        assert!(parse(&b).is_err());
    }
}
