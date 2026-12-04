//! Parser for lines of `/proc/self/maps` (pure code, unit tested on every
//! platform).

/// One parsed mapping line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mapping<'a> {
    /// Start address.
    pub start: usize,
    /// End address (exclusive).
    pub end: usize,
    /// Permission string, for example `r-xp`.
    pub perms: &'a str,
    /// Path of the mapped file, or a pseudo name such as `[heap]`, or empty.
    pub path: &'a str,
}

impl Mapping<'_> {
    /// Returns `true` when the mapping is backed by a file on disk.
    pub fn is_file(&self) -> bool {
        self.path.starts_with('/')
    }
}

/// Parses one line: `start-end perms offset dev inode path`.
pub(crate) fn parse_line(line: &str) -> Option<Mapping<'_>> {
    let mut rest = line.trim_end();
    let mut fields = [""; 5];
    for slot in fields.iter_mut() {
        rest = rest.trim_start();
        let end = rest.find(' ').unwrap_or(rest.len());
        *slot = &rest[..end];
        rest = &rest[end..];
    }
    let path = rest.trim_start();
    let (start, end) = fields[0].split_once('-')?;
    let start = usize::from_str_radix(start, 16).ok()?;
    let end = usize::from_str_radix(end, 16).ok()?;
    if end < start || fields[1].len() != 4 {
        return None;
    }
    Some(Mapping {
        start,
        end,
        perms: fields[1],
        path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_file_mapping() {
        let m = parse_line(
            "55d0c0a00000-55d0c0a21000 r-xp 00002000 08:01 1234   /usr/bin/game with space",
        )
        .unwrap();
        assert_eq!(m.start, 0x55d0c0a00000);
        assert_eq!(m.end, 0x55d0c0a21000);
        assert_eq!(m.perms, "r-xp");
        assert_eq!(m.path, "/usr/bin/game with space");
        assert!(m.is_file());
    }

    #[test]
    fn parses_anonymous_and_pseudo() {
        let anon = parse_line("7f00-8f00 rw-p 00000000 00:00 0").unwrap();
        assert_eq!(anon.path, "");
        assert!(!anon.is_file());
        let heap = parse_line("7f00-8f00 rw-p 00000000 00:00 0    [heap]").unwrap();
        assert_eq!(heap.path, "[heap]");
        assert!(!heap.is_file());
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_line("").is_none());
        assert!(parse_line("zz-yy r-xp 0 0 0 /x").is_none());
        assert!(parse_line("10-5 r-xp 0 0 0 /x").is_none());
    }
}
