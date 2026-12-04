//! Driver image load classification.
//!
//! The Windows driver registers `PsSetLoadImageNotifyRoutine`. While a
//! protected game runs it passes every kernel mode image load to
//! [`classify`]. User mode image loads are ignored: they are covered by the
//! tier 2 module signal of `valkyr-client`, which is opt in.
//!
//! The known bad list holds the file names of public, widely abused
//! vulnerable drivers (the "bring your own vulnerable driver" technique).
//! A name match is a hint, not proof: names are trivial to change, which is
//! why the signature level check exists next to it. Microsoft's own
//! vulnerable driver blocklist, when enabled, stops most of these before
//! they load at all.

/// `SE_SIGNING_LEVEL_UNCHECKED`.
pub const SIGNING_LEVEL_UNCHECKED: u8 = 0;
/// `SE_SIGNING_LEVEL_UNSIGNED`.
pub const SIGNING_LEVEL_UNSIGNED: u8 = 1;
/// `SE_SIGNING_LEVEL_AUTHENTICODE`.
pub const SIGNING_LEVEL_AUTHENTICODE: u8 = 4;

/// Lower case file names of publicly documented vulnerable drivers that
/// cheats load to reach kernel memory. Kept short on purpose: this is a
/// hint list, the authoritative list is Microsoft's driver blocklist.
pub const KNOWN_BAD: &[&str] = &[
    "capcom.sys",
    "dbutil_2_3.sys",
    "rtcore64.sys",
    "gdrv.sys",
    "iqvw64e.sys",
    "asrdrv101.sys",
    "mhyprot2.sys",
    "kprocesshacker.sys",
    "winring0x64.sys",
    "atillk64.sys",
];

/// Why a driver load was reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ImageVerdict {
    /// Nothing to report.
    Ok = 0,
    /// The kernel reports the image as unsigned or unchecked (only
    /// possible with test signing or debugging enabled).
    Unsigned = 1,
    /// The file name is on [`KNOWN_BAD`].
    KnownBad = 2,
    /// Both of the above.
    UnsignedKnownBad = 3,
}

/// Facts about one image load, gathered from `IMAGE_INFO`.
#[derive(Debug, Clone, Copy)]
pub struct ImageLoad<'a> {
    /// `IMAGE_INFO.SystemModeImage`: the image is a kernel driver.
    pub system_mode: bool,
    /// `IMAGE_INFO.ImageSignatureLevel`, when `ExtendedInfoPresent`.
    pub signature_level: Option<u8>,
    /// File name part of the image path, UTF-16 as the kernel gives it.
    pub file_name: &'a [u16],
}

/// Classifies one image load. Pure, no allocation.
pub fn classify(load: &ImageLoad<'_>) -> ImageVerdict {
    if !load.system_mode {
        return ImageVerdict::Ok;
    }
    let unsigned = matches!(
        load.signature_level,
        Some(SIGNING_LEVEL_UNCHECKED) | Some(SIGNING_LEVEL_UNSIGNED)
    );
    let bad = KNOWN_BAD
        .iter()
        .any(|b| eq_ignore_ascii_case_utf16(load.file_name, b));
    match (unsigned, bad) {
        (false, false) => ImageVerdict::Ok,
        (true, false) => ImageVerdict::Unsigned,
        (false, true) => ImageVerdict::KnownBad,
        (true, true) => ImageVerdict::UnsignedKnownBad,
    }
}

/// Returns the part of a UTF-16 path after the last `\` or `/`.
pub fn file_name_of(path: &[u16]) -> &[u16] {
    match path
        .iter()
        .rposition(|&c| c == 0x5c || c == u16::from(b'/'))
    {
        Some(i) => &path[i + 1..],
        None => path,
    }
}

/// ASCII case insensitive comparison of a UTF-16 string with an ASCII
/// string. Non ASCII code units never match.
pub fn eq_ignore_ascii_case_utf16(a: &[u16], b: &str) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.bytes())
            .all(|(&x, y)| x < 0x80 && (x as u8).eq_ignore_ascii_case(&y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> [u16; 64] {
        let mut out = [0u16; 64];
        for (i, c) in s.encode_utf16().enumerate() {
            out[i] = c;
        }
        out
    }

    fn load<'a>(name: &'a [u16], level: Option<u8>) -> ImageLoad<'a> {
        ImageLoad {
            system_mode: true,
            signature_level: level,
            file_name: name,
        }
    }

    #[test]
    fn signed_known_good_driver_is_ok() {
        let n = w("nvlddmkm.sys");
        let n = &n[..12];
        assert_eq!(classify(&load(n, Some(12))), ImageVerdict::Ok);
    }

    #[test]
    fn unsigned_and_bad_names_are_reported() {
        let n = w("RTCore64.SYS");
        let n = &n[..12];
        assert_eq!(classify(&load(n, Some(8))), ImageVerdict::KnownBad);
        assert_eq!(classify(&load(n, Some(1))), ImageVerdict::UnsignedKnownBad);
        let m = w("mine.sys");
        assert_eq!(classify(&load(&m[..8], Some(0))), ImageVerdict::Unsigned);
        assert_eq!(classify(&load(&m[..8], None)), ImageVerdict::Ok);
    }

    #[test]
    fn user_mode_images_are_ignored() {
        let n = w("capcom.sys");
        let mut l = load(&n[..10], Some(1));
        l.system_mode = false;
        assert_eq!(classify(&l), ImageVerdict::Ok);
    }

    #[test]
    fn file_name_split() {
        let p: [u16; 20] = {
            let mut a = [0u16; 20];
            for (i, c) in r"\a\b/c.sys".encode_utf16().enumerate() {
                a[i] = c;
            }
            a
        };
        assert_eq!(file_name_of(&p[..10]).len(), 5);
        assert_eq!(file_name_of(&p[..1]).len(), 0);
        assert!(eq_ignore_ascii_case_utf16(&[0x63], "C"));
        assert!(!eq_ignore_ascii_case_utf16(&[0x0130], "i"));
    }
}
