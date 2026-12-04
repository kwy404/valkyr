//! Executable memory that no loaded image backs.
//!
//! Injected code has to live somewhere executable. A DLL loaded the normal
//! way is an image mapping and shows up in the module list; manually
//! mapped DLLs and shellcode sit in private (or pagefile backed) memory
//! instead. Engines with a JIT (Mono, .NET, LuaJIT, embedded browsers)
//! also allocate executable private memory, which is why the plain signal
//! is weak, the game policy can mark itself as JIT using, and the strong
//! variant needs a PE header at the start of the region.

use crate::finding::{Finding, Signal};
use crate::pe::looks_like_image;

/// Kind of backing of a memory region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backing {
    /// Mapped from an image file by the loader.
    Image,
    /// Mapped from a section that is not an image (file or pagefile).
    Mapped,
    /// Private allocation.
    Private,
}

/// One committed region of the game's address space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    /// Start address.
    pub base: u64,
    /// Size in bytes.
    pub size: u64,
    /// Backing.
    pub backing: Backing,
    /// Executable.
    pub exec: bool,
    /// Writable.
    pub write: bool,
}

impl Region {
    /// Executable and not backed by an image.
    pub fn is_unbacked_exec(&self) -> bool {
        self.exec && self.backing != Backing::Image && self.size > 0
    }
}

/// Totals for the unbacked executable regions of one pass.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnbackedSummary {
    /// Number of regions.
    pub regions: u32,
    /// Total bytes.
    pub bytes: u64,
    /// Regions that are writable and executable at once.
    pub rwx: u32,
    /// Regions that start with a PE header.
    pub images: u32,
}

/// Summarizes the regions. `head` reads the first bytes of a region (for
/// the PE header test) from the game's own memory.
pub fn summarize<H: FnMut(&Region) -> Option<Vec<u8>>>(
    regions: &[Region],
    mut head: H,
) -> (UnbackedSummary, Vec<Region>) {
    let mut s = UnbackedSummary::default();
    let mut images = Vec::new();
    for r in regions.iter().filter(|r| r.is_unbacked_exec()) {
        s.regions += 1;
        s.bytes = s.bytes.saturating_add(r.size);
        if r.write {
            s.rwx += 1;
        }
        if head(r).is_some_and(|b| looks_like_image(&b)) {
            s.images += 1;
            images.push(*r);
        }
    }
    (s, images)
}

/// Turns a summary into findings. `jit` is the game's declaration that it
/// runs a JIT, which lowers the weight of plain unbacked code further.
pub fn findings(s: &UnbackedSummary, jit: bool) -> Vec<Finding> {
    let mut out = Vec::new();
    if s.images > 0 {
        out.push(
            Finding::new(Signal::ManualMappedImage)
                .with("regions_with_image_header", s.images as f64, "count")
                .with("unbacked_bytes", s.bytes as f64, "bytes"),
        );
    }
    if s.regions > 0 {
        let w = Signal::UnbackedExecutable.default_weight() * if jit { 0.3 } else { 1.0 };
        out.push(
            Finding::new(Signal::UnbackedExecutable)
                .weight(w)
                .with("regions", s.regions as f64, "count")
                .with("bytes", s.bytes as f64, "bytes")
                .with("rwx_regions", s.rwx as f64, "count")
                .with("jit_declared", jit as u8 as f64, "bool"),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(base: u64, backing: Backing, exec: bool, write: bool) -> Region {
        Region {
            base,
            size: 0x1000,
            backing,
            exec,
            write,
        }
    }

    #[test]
    fn only_unbacked_exec_counts() {
        let regions = [
            r(0x1000, Backing::Image, true, false),
            r(0x2000, Backing::Private, false, true),
            r(0x3000, Backing::Private, true, true),
            r(0x4000, Backing::Mapped, true, false),
        ];
        let mut pe = vec![0u8; 0x200];
        pe[..2].copy_from_slice(b"MZ");
        pe[0x3c] = 0x80;
        pe[0x80..0x84].copy_from_slice(b"PE\0\0");
        let (s, imgs) = summarize(&regions, |reg| (reg.base == 0x4000).then(|| pe.clone()));
        assert_eq!(
            s,
            UnbackedSummary {
                regions: 2,
                bytes: 0x2000,
                rwx: 1,
                images: 1
            }
        );
        assert_eq!(imgs.len(), 1);
        let f = findings(&s, false);
        assert_eq!(f[0].signal, Signal::ManualMappedImage);
        assert_eq!(f[1].signal, Signal::UnbackedExecutable);
        let jit = findings(&s, true);
        assert!(jit[1].weight < f[1].weight);
    }

    #[test]
    fn clean_process_has_no_findings() {
        let (s, _) = summarize(&[r(0x1000, Backing::Image, true, false)], |_| None);
        assert!(findings(&s, false).is_empty());
    }
}
