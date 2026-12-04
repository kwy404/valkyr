//! Tiny BTF reader: finds the byte offset of one member of one struct in
//! the running kernel's type information (`/sys/kernel/btf/vmlinux`).
//!
//! The eBPF LSM program needs `task_struct.tgid` to know which process a
//! ptrace style access targets. Field offsets differ between kernels, and
//! the Rust eBPF toolchain cannot yet emit CO-RE relocations for it, so the
//! agent looks the offset up here at load time and passes it to the
//! program through its `CONFIG` map. Pure code, unit tested everywhere.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

const MAGIC: u16 = 0xeb9f;
const KIND_STRUCT: u32 = 4;

fn u16_at(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

fn string(strings: &[u8], off: u32) -> Option<&[u8]> {
    let s = strings.get(off as usize..)?;
    let end = s.iter().position(|c| *c == 0)?;
    Some(&s[..end])
}

/// Extra bytes that follow a type record of `kind` with `vlen` entries.
fn trailer(kind: u32, vlen: usize) -> Option<usize> {
    Some(match kind {
        1 => 4,                    // INT
        2 | 7..=12 | 14 | 18 => 0, // PTR, FWD, TYPEDEF, VOLATILE, CONST, RESTRICT, FUNC, FLOAT, TYPE_TAG
        3 => 12,                   // ARRAY
        4 | 5 => 12 * vlen,        // STRUCT, UNION
        6 => 8 * vlen,             // ENUM
        13 => 8 * vlen,            // FUNC_PROTO
        15 => 4,                   // VAR
        16 => 12 * vlen,           // DATASEC
        17 => 4,                   // DECL_TAG
        19 => 12 * vlen,           // ENUM64
        _ => return None,
    })
}

/// Byte offset of `member` in the struct named `name`, top level members
/// only. `None` when the data is not BTF, the struct or member does not
/// exist, or the member is a bitfield.
pub fn member_offset(btf: &[u8], name: &str, member: &str) -> Option<u32> {
    if u16_at(btf, 0)? != MAGIC {
        return None;
    }
    let hdr_len = u32_at(btf, 4)? as usize;
    let type_off = u32_at(btf, 8)? as usize;
    let type_len = u32_at(btf, 12)? as usize;
    let str_off = u32_at(btf, 16)? as usize;
    let str_len = u32_at(btf, 20)? as usize;
    let types = btf.get(hdr_len + type_off..hdr_len + type_off + type_len)?;
    let strings = btf.get(hdr_len + str_off..hdr_len + str_off + str_len)?;
    let mut o = 0usize;
    while o + 12 <= types.len() {
        let name_off = u32_at(types, o)?;
        let info = u32_at(types, o + 4)?;
        let vlen = (info & 0xffff) as usize;
        let kind = (info >> 24) & 0x1f;
        let kind_flag = info >> 31 == 1;
        let extra = trailer(kind, vlen)?;
        if kind == KIND_STRUCT && string(strings, name_off) == Some(name.as_bytes()) {
            for m in 0..vlen {
                let base = o + 12 + m * 12;
                let m_name = u32_at(types, base)?;
                let m_off = u32_at(types, base + 8)?;
                if string(strings, m_name) == Some(member.as_bytes()) {
                    // With kind_flag the offset packs a bitfield size in the
                    // top 8 bits; a plain member has size 0 there.
                    let (bits, bitfield) = if kind_flag {
                        (m_off & 0x00ff_ffff, m_off >> 24 != 0)
                    } else {
                        (m_off, false)
                    };
                    if bitfield || bits % 8 != 0 {
                        return None;
                    }
                    return Some(bits / 8);
                }
            }
        }
        o += 12 + extra;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BTF with: INT "int"; STRUCT "task_struct" { int pid @ 0x10, int tgid @ 0x14 };
    /// STRUCT "other" { int tgid @ 0 }.
    fn sample() -> Vec<u8> {
        let strings = b"\0int\0task_struct\0pid\0tgid\0other\0".to_vec();
        let s = |x: &str| {
            strings
                .windows(x.len() + 1)
                .position(|w| &w[..x.len()] == x.as_bytes() && w[x.len()] == 0)
                .unwrap() as u32
        };
        let mut t = Vec::new();
        let rec = |t: &mut Vec<u8>, name: u32, kind: u32, vlen: u32, size: u32| {
            t.extend_from_slice(&name.to_le_bytes());
            t.extend_from_slice(&((kind << 24) | vlen).to_le_bytes());
            t.extend_from_slice(&size.to_le_bytes());
        };
        rec(&mut t, s("int"), 1, 0, 4);
        t.extend_from_slice(&0x0100_0020u32.to_le_bytes());
        rec(&mut t, s("other"), 4, 1, 4);
        t.extend_from_slice(&s("tgid").to_le_bytes());
        t.extend_from_slice(&1u32.to_le_bytes());
        t.extend_from_slice(&0u32.to_le_bytes());
        rec(&mut t, s("task_struct"), 4, 2, 0x100);
        for (n, off) in [(s("pid"), 0x10u32 * 8), (s("tgid"), 0x14 * 8)] {
            t.extend_from_slice(&n.to_le_bytes());
            t.extend_from_slice(&1u32.to_le_bytes());
            t.extend_from_slice(&off.to_le_bytes());
        }
        let mut b = Vec::new();
        b.extend_from_slice(&MAGIC.to_le_bytes());
        b.push(1);
        b.push(0);
        b.extend_from_slice(&24u32.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&(t.len() as u32).to_le_bytes());
        b.extend_from_slice(&(t.len() as u32).to_le_bytes());
        b.extend_from_slice(&(strings.len() as u32).to_le_bytes());
        b.extend_from_slice(&t);
        b.extend_from_slice(&strings);
        b
    }

    #[test]
    fn finds_member_offsets() {
        let b = sample();
        assert_eq!(member_offset(&b, "task_struct", "tgid"), Some(0x14));
        assert_eq!(member_offset(&b, "task_struct", "pid"), Some(0x10));
        assert_eq!(member_offset(&b, "other", "tgid"), Some(0));
        assert_eq!(member_offset(&b, "task_struct", "comm"), None);
        assert_eq!(member_offset(&b, "missing", "tgid"), None);
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(member_offset(&[0u8; 64], "task_struct", "tgid"), None);
        let mut b = sample();
        b.truncate(40);
        assert_eq!(member_offset(&b, "task_struct", "tgid"), None);
    }
}
