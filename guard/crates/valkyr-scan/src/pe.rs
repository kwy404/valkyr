//! Minimal parser for PE images already mapped in memory.
//!
//! Every read goes through a caller supplied function so the parser works
//! the same on a live module (the Windows probe reads its own process with
//! `ReadProcessMemory`, which fails cleanly on unmapped pages) and on a
//! byte buffer in tests. Counts are bounded so a corrupted or hostile
//! header cannot make the scanner loop or allocate without limit.

use crate::model::Section;

/// Most sections read from one image.
pub const MAX_SECTIONS: usize = 96;
/// Most exports read from one image.
pub const MAX_EXPORTS: usize = 20_000;
/// Most import descriptors read from one image.
pub const MAX_IMPORT_DLLS: usize = 512;
/// Most thunks read per imported library.
pub const MAX_THUNKS: usize = 8192;

const SCN_EXECUTE: u32 = 0x2000_0000;
const SCN_WRITE: u32 = 0x8000_0000;
const SCN_CODE: u32 = 0x0000_0020;

/// Parsed headers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Headers {
    /// PE32+ (64 bit) image.
    pub is64: bool,
    /// `SizeOfImage`.
    pub size_of_image: u32,
    /// Sections with absolute addresses.
    pub sections: Vec<Section>,
    /// Export directory (rva, size).
    pub export_dir: (u32, u32),
    /// Import directory (rva, size).
    pub import_dir: (u32, u32),
}

/// One export.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Export {
    /// Name, or `#<ordinal>` for exports by ordinal only.
    pub name: String,
    /// Absolute address of the entry in the export address table.
    pub slot: u64,
    /// The RVA stored in that entry.
    pub rva: u32,
    /// The entry is a forwarder string, not code.
    pub forwarder: bool,
}

/// One resolved import.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    /// Lower case name of the library the import comes from.
    pub dll: String,
    /// Function name, or `#<ordinal>`.
    pub function: String,
    /// Absolute address of the import address table slot.
    pub slot: u64,
    /// The address stored in the slot.
    pub value: u64,
}

fn u16_at(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}
fn u64_at(b: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?))
}

/// Returns true when `b` starts with a DOS header that points to a PE
/// signature inside `b`.
pub fn looks_like_image(b: &[u8]) -> bool {
    if b.get(..2) != Some(b"MZ") {
        return false;
    }
    match u32_at(b, 0x3c) {
        Some(o) if (o as usize) < 4096 => b.get(o as usize..o as usize + 4) == Some(b"PE\0\0"),
        _ => false,
    }
}

/// Reads the headers of the image at `base`.
pub fn headers<R: FnMut(u64, usize) -> Option<Vec<u8>>>(
    read: &mut R,
    base: u64,
) -> Option<Headers> {
    let dos = read(base, 64)?;
    if dos.get(..2) != Some(b"MZ") {
        return None;
    }
    let lfanew = u32_at(&dos, 0x3c)? as u64;
    if lfanew > 4096 {
        return None;
    }
    let nt = read(base + lfanew, 24 + 240)?;
    if nt.get(..4) != Some(b"PE\0\0") {
        return None;
    }
    let nsec = u16_at(&nt, 6)? as usize;
    let opt_size = u16_at(&nt, 20)? as usize;
    let opt = 24;
    let magic = u16_at(&nt, opt)?;
    let is64 = match magic {
        0x20b => true,
        0x10b => false,
        _ => return None,
    };
    let size_of_image = u32_at(&nt, opt + 56)?;
    let (count_at, dirs_at) = if is64 {
        (opt + 108, opt + 112)
    } else {
        (opt + 92, opt + 96)
    };
    let ndirs = u32_at(&nt, count_at)? as usize;
    let dir = |i: usize| -> (u32, u32) {
        if i >= ndirs {
            return (0, 0);
        }
        (
            u32_at(&nt, dirs_at + i * 8).unwrap_or(0),
            u32_at(&nt, dirs_at + i * 8 + 4).unwrap_or(0),
        )
    };
    let export_dir = dir(0);
    let import_dir = dir(1);
    let nsec = nsec.min(MAX_SECTIONS);
    let table = read(base + lfanew + 24 + opt_size as u64, nsec * 40)?;
    let mut sections = Vec::with_capacity(nsec);
    for i in 0..nsec {
        let s = &table[i * 40..i * 40 + 40];
        let name_end = s[..8].iter().position(|c| *c == 0).unwrap_or(8);
        let name = String::from_utf8_lossy(&s[..name_end]).into_owned();
        let vsize = u32_at(s, 8)?;
        let va = u32_at(s, 12)?;
        let raw = u32_at(s, 16)?;
        let ch = u32_at(s, 36)?;
        let len = if vsize == 0 { raw } else { vsize };
        if va as u64 + len as u64 > size_of_image as u64 {
            continue;
        }
        sections.push(Section {
            name,
            addr: base + va as u64,
            len: len as u64,
            exec: ch & (SCN_EXECUTE | SCN_CODE) != 0,
            write: ch & SCN_WRITE != 0,
        });
    }
    Some(Headers {
        is64,
        size_of_image,
        sections,
        export_dir,
        import_dir,
    })
}

fn c_string<R: FnMut(u64, usize) -> Option<Vec<u8>>>(
    read: &mut R,
    addr: u64,
    max: usize,
) -> Option<String> {
    let b = read(addr, max).or_else(|| read(addr, 32))?;
    let end = b.iter().position(|c| *c == 0)?;
    let s = &b[..end];
    if s.is_empty() || !s.iter().all(|c| c.is_ascii_graphic()) {
        return None;
    }
    Some(String::from_utf8_lossy(s).into_owned())
}

/// Reads the export table.
pub fn exports<R: FnMut(u64, usize) -> Option<Vec<u8>>>(
    read: &mut R,
    base: u64,
    h: &Headers,
) -> Vec<Export> {
    let (dir_rva, dir_size) = h.export_dir;
    let mut out = Vec::new();
    if dir_rva == 0 || dir_rva >= h.size_of_image {
        return out;
    }
    let Some(d) = read(base + dir_rva as u64, 40) else {
        return out;
    };
    let ord_base = u32_at(&d, 16).unwrap_or(0);
    let nfun = (u32_at(&d, 20).unwrap_or(0) as usize).min(MAX_EXPORTS);
    let nnames = (u32_at(&d, 24).unwrap_or(0) as usize).min(MAX_EXPORTS);
    let funcs_rva = u32_at(&d, 28).unwrap_or(0) as u64;
    let names_rva = u32_at(&d, 32).unwrap_or(0) as u64;
    let ords_rva = u32_at(&d, 36).unwrap_or(0) as u64;
    if nfun == 0 || funcs_rva == 0 {
        return out;
    }
    let Some(funcs) = read(base + funcs_rva, nfun * 4) else {
        return out;
    };
    let mut names: Vec<Option<String>> = vec![None; nfun];
    if nnames > 0 && names_rva != 0 && ords_rva != 0 {
        if let (Some(np), Some(op)) = (
            read(base + names_rva, nnames * 4),
            read(base + ords_rva, nnames * 2),
        ) {
            for i in 0..nnames {
                let (Some(nrva), Some(ord)) = (u32_at(&np, i * 4), u16_at(&op, i * 2)) else {
                    continue;
                };
                let ord = ord as usize;
                if ord < nfun && names[ord].is_none() && nrva < h.size_of_image {
                    names[ord] = c_string(read, base + nrva as u64, 128);
                }
            }
        }
    }
    for (i, name) in names.into_iter().enumerate() {
        let rva = u32_at(&funcs, i * 4).unwrap_or(0);
        if rva == 0 {
            continue;
        }
        let forwarder = rva >= dir_rva && rva < dir_rva.saturating_add(dir_size);
        out.push(Export {
            name: name.unwrap_or_else(|| format!("#{}", ord_base as usize + i)),
            slot: base + funcs_rva + i as u64 * 4,
            rva,
            forwarder,
        });
    }
    out
}

/// Reads the import address table.
pub fn imports<R: FnMut(u64, usize) -> Option<Vec<u8>>>(
    read: &mut R,
    base: u64,
    h: &Headers,
) -> Vec<Import> {
    let (dir_rva, _) = h.import_dir;
    let mut out = Vec::new();
    if dir_rva == 0 || dir_rva >= h.size_of_image {
        return out;
    }
    let tsize = if h.is64 { 8 } else { 4 };
    for i in 0..MAX_IMPORT_DLLS {
        let Some(d) = read(base + dir_rva as u64 + i as u64 * 20, 20) else {
            break;
        };
        if d.iter().all(|b| *b == 0) {
            break;
        }
        let oft = u32_at(&d, 0).unwrap_or(0) as u64;
        let name_rva = u32_at(&d, 12).unwrap_or(0) as u64;
        let ft = u32_at(&d, 16).unwrap_or(0) as u64;
        if ft == 0 || name_rva == 0 {
            continue;
        }
        let Some(dll) = c_string(read, base + name_rva, 256) else {
            continue;
        };
        let dll = dll.to_ascii_lowercase();
        let lookup = if oft != 0 { oft } else { ft };
        for j in 0..MAX_THUNKS {
            let off = j as u64 * tsize;
            let Some(slot_bytes) = read(base + ft + off, tsize as usize) else {
                break;
            };
            let value = if h.is64 {
                u64_at(&slot_bytes, 0).unwrap_or(0)
            } else {
                u32_at(&slot_bytes, 0).unwrap_or(0) as u64
            };
            if value == 0 {
                break;
            }
            let hint = read(base + lookup + off, tsize as usize).map(|b| {
                if h.is64 {
                    u64_at(&b, 0).unwrap_or(0)
                } else {
                    u32_at(&b, 0).unwrap_or(0) as u64
                }
            });
            let ord_flag = if h.is64 { 1u64 << 63 } else { 1u64 << 31 };
            let function = match hint {
                Some(t) if oft != 0 && t & ord_flag != 0 => format!("#{}", t & 0xffff),
                Some(t) if oft != 0 && t != 0 && t < h.size_of_image as u64 => {
                    c_string(read, base + t + 2, 128).unwrap_or_else(|| format!("@{j}"))
                }
                _ => format!("@{j}"),
            };
            out.push(Import {
                dll: dll.clone(),
                function,
                slot: base + ft + off,
                value,
            });
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod testimg {
    //! Builds a small PE32+ image in memory for tests.

    /// Layout of the synthetic image (all RVAs).
    pub const TEXT: u32 = 0x1000;
    pub const RDATA: u32 = 0x2000;
    pub const DATA: u32 = 0x3000;
    pub const SIZE: u32 = 0x4000;
    pub const EXPORT_DIR: u32 = RDATA;
    pub const IMPORT_DIR: u32 = RDATA + 0x400;
    pub const IAT: u32 = RDATA + 0x600;

    fn put(b: &mut [u8], o: usize, v: &[u8]) {
        b[o..o + v.len()].copy_from_slice(v);
    }

    /// An image with two exports (`Alpha` at 0x1000, `Beta` forwarded) and
    /// two imports from `KERNEL32.dll` (`LoadLibraryW` and ordinal 7) whose
    /// slots hold `iat_values`.
    pub fn build(iat_values: [u64; 2]) -> Vec<u8> {
        let mut b = vec![0u8; SIZE as usize];
        put(&mut b, 0, b"MZ");
        put(&mut b, 0x3c, &0x80u32.to_le_bytes());
        let nt = 0x80;
        put(&mut b, nt, b"PE\0\0");
        put(&mut b, nt + 4, &0x8664u16.to_le_bytes());
        put(&mut b, nt + 6, &3u16.to_le_bytes());
        put(&mut b, nt + 20, &240u16.to_le_bytes());
        let opt = nt + 24;
        put(&mut b, opt, &0x20bu16.to_le_bytes());
        put(&mut b, opt + 56, &SIZE.to_le_bytes());
        put(&mut b, opt + 108, &16u32.to_le_bytes());
        put(&mut b, opt + 112, &EXPORT_DIR.to_le_bytes());
        put(&mut b, opt + 116, &0x100u32.to_le_bytes());
        put(&mut b, opt + 120, &IMPORT_DIR.to_le_bytes());
        put(&mut b, opt + 124, &40u32.to_le_bytes());
        let sec = opt + 240;
        let secs: [(&[u8], u32, u32); 3] = [
            (b".text", TEXT, 0x6000_0020),
            (b".rdata", RDATA, 0x4000_0040),
            (b".data", DATA, 0xc000_0040),
        ];
        for (i, (name, va, ch)) in secs.iter().enumerate() {
            let s = sec + i * 40;
            put(&mut b, s, name);
            put(&mut b, s + 8, &0x1000u32.to_le_bytes());
            put(&mut b, s + 12, &va.to_le_bytes());
            put(&mut b, s + 36, &ch.to_le_bytes());
        }
        // Code: a plain prologue at the start of .text.
        put(
            &mut b,
            TEXT as usize,
            &[0x48, 0x89, 0x5c, 0x24, 0x08, 0x57, 0x48, 0x83, 0xec, 0x20],
        );
        // Export directory.
        let e = EXPORT_DIR as usize;
        put(&mut b, e + 16, &1u32.to_le_bytes());
        put(&mut b, e + 20, &3u32.to_le_bytes());
        put(&mut b, e + 24, &2u32.to_le_bytes());
        put(&mut b, e + 28, &(EXPORT_DIR + 0x40).to_le_bytes());
        put(&mut b, e + 32, &(EXPORT_DIR + 0x60).to_le_bytes());
        put(&mut b, e + 36, &(EXPORT_DIR + 0x70).to_le_bytes());
        put(&mut b, e + 0x40, &TEXT.to_le_bytes());
        put(&mut b, e + 0x44, &(EXPORT_DIR + 0xa0).to_le_bytes());
        put(&mut b, e + 0x48, &(TEXT + 0x10).to_le_bytes());
        put(&mut b, e + 0x60, &(EXPORT_DIR + 0x80).to_le_bytes());
        put(&mut b, e + 0x64, &(EXPORT_DIR + 0x90).to_le_bytes());
        put(&mut b, e + 0x70, &0u16.to_le_bytes());
        put(&mut b, e + 0x72, &1u16.to_le_bytes());
        put(&mut b, e + 0x80, b"Alpha\0");
        put(&mut b, e + 0x90, b"Beta\0");
        put(&mut b, e + 0xa0, b"OTHER.Beta\0");
        // Import directory: one descriptor plus terminator.
        let d = IMPORT_DIR as usize;
        let ilt = IMPORT_DIR + 0x100;
        put(&mut b, d, &ilt.to_le_bytes());
        put(&mut b, d + 12, &(IMPORT_DIR + 0x180).to_le_bytes());
        put(&mut b, d + 16, &IAT.to_le_bytes());
        put(
            &mut b,
            ilt as usize,
            &((IMPORT_DIR + 0x1a0) as u64).to_le_bytes(),
        );
        put(&mut b, ilt as usize + 8, &((1u64 << 63) | 7).to_le_bytes());
        put(&mut b, (IMPORT_DIR + 0x180) as usize, b"KERNEL32.dll\0");
        put(&mut b, (IMPORT_DIR + 0x1a2) as usize, b"LoadLibraryW\0");
        put(&mut b, IAT as usize, &iat_values[0].to_le_bytes());
        put(&mut b, IAT as usize + 8, &iat_values[1].to_le_bytes());
        b
    }

    /// A reader over `img` mapped at `base`.
    pub fn reader(img: &[u8], base: u64) -> impl FnMut(u64, usize) -> Option<Vec<u8>> + '_ {
        move |addr, len| {
            let off = addr.checked_sub(base)? as usize;
            let end = off.checked_add(len)?;
            if end > img.len() {
                let avail = img.get(off..)?;
                return if avail.len() >= 32 {
                    Some(avail.to_vec())
                } else {
                    None
                };
            }
            Some(img[off..end].to_vec())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testimg::*;
    use super::*;

    const BASE: u64 = 0x1400_0000;

    #[test]
    fn parses_headers_and_sections() {
        let img = build([1, 2]);
        let h = headers(&mut reader(&img, BASE), BASE).unwrap();
        assert!(h.is64);
        assert_eq!(h.size_of_image, SIZE);
        let names: Vec<&str> = h.sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, [".text", ".rdata", ".data"]);
        assert!(h.sections[0].exec && !h.sections[0].write);
        assert!(h.sections[1].is_immutable() && !h.sections[2].is_immutable());
        assert_eq!(h.sections[0].addr, BASE + TEXT as u64);
        assert!(looks_like_image(&img));
        assert!(!looks_like_image(&img[1..]));
    }

    #[test]
    fn parses_exports_with_forwarders() {
        let img = build([1, 2]);
        let mut r = reader(&img, BASE);
        let h = headers(&mut r, BASE).unwrap();
        let ex = exports(&mut r, BASE, &h);
        assert_eq!(ex.len(), 3);
        assert_eq!(
            (ex[0].name.as_str(), ex[0].rva, ex[0].forwarder),
            ("Alpha", TEXT, false)
        );
        assert_eq!((ex[1].name.as_str(), ex[1].forwarder), ("Beta", true));
        assert_eq!(ex[2].name, "#3");
        assert_eq!(ex[0].slot, BASE + EXPORT_DIR as u64 + 0x40);
    }

    #[test]
    fn parses_imports() {
        let img = build([0x7ff0_0000_1000, 0x7ff0_0000_2000]);
        let mut r = reader(&img, BASE);
        let h = headers(&mut r, BASE).unwrap();
        let im = imports(&mut r, BASE, &h);
        assert_eq!(im.len(), 2);
        assert_eq!(im[0].dll, "kernel32.dll");
        assert_eq!(im[0].function, "LoadLibraryW");
        assert_eq!(im[0].value, 0x7ff0_0000_1000);
        assert_eq!(im[1].function, "#7");
        assert_eq!(im[1].slot, BASE + IAT as u64 + 8);
    }

    #[test]
    fn rejects_garbage() {
        let mut img = build([1, 2]);
        img[0x80] = b'X';
        assert!(headers(&mut reader(&img, BASE), BASE).is_none());
        let zero = vec![0u8; 512];
        assert!(headers(&mut reader(&zero, BASE), BASE).is_none());
    }
}
