//! Wildcard byte patterns, as used by signature packs.
//!
//! Syntax: hex bytes separated by spaces, `??` (or `?`) for any byte, for
//! example `48 8B 05 ?? ?? ?? ?? 48 85 C0`. A pattern needs at least three
//! fixed bytes so a pack cannot ask for a scan that matches everything.

/// Longest pattern accepted.
pub const MAX_LEN: usize = 256;
/// Fewest fixed (non wildcard) bytes accepted.
pub const MIN_FIXED: usize = 3;

/// A parsed pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    bytes: Vec<u8>,
    mask: Vec<bool>,
    anchor: usize,
}

/// Why a pattern was rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatternError {
    /// A token is neither a hex byte nor a wildcard.
    BadToken(String),
    /// Longer than [`MAX_LEN`].
    TooLong,
    /// Fewer than [`MIN_FIXED`] fixed bytes.
    TooVague,
}

impl Pattern {
    /// Parses the text form.
    pub fn parse(s: &str) -> Result<Pattern, PatternError> {
        let mut bytes = Vec::new();
        let mut mask = Vec::new();
        for tok in s.split_ascii_whitespace() {
            if tok == "??" || tok == "?" {
                bytes.push(0);
                mask.push(false);
                continue;
            }
            if tok.len() != 2 {
                return Err(PatternError::BadToken(tok.into()));
            }
            let v = u8::from_str_radix(tok, 16).map_err(|_| PatternError::BadToken(tok.into()))?;
            bytes.push(v);
            mask.push(true);
        }
        if bytes.len() > MAX_LEN {
            return Err(PatternError::TooLong);
        }
        if mask.iter().filter(|m| **m).count() < MIN_FIXED {
            return Err(PatternError::TooVague);
        }
        let anchor = mask.iter().position(|m| *m).unwrap_or(0);
        Ok(Pattern {
            bytes,
            mask,
            anchor,
        })
    }

    /// Pattern length in bytes.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Always false: empty patterns are rejected by [`Pattern::parse`].
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    fn matches_at(&self, hay: &[u8], at: usize) -> bool {
        self.bytes
            .iter()
            .zip(&self.mask)
            .zip(&hay[at..at + self.bytes.len()])
            .all(|((b, m), h)| !*m || b == h)
    }

    /// Offset of the first match in `hay`.
    pub fn find(&self, hay: &[u8]) -> Option<usize> {
        let n = self.bytes.len();
        if hay.len() < n {
            return None;
        }
        let first = self.bytes[self.anchor];
        let last_start = hay.len() - n;
        let mut i = self.anchor;
        while i <= last_start + self.anchor {
            match hay[i..=last_start + self.anchor]
                .iter()
                .position(|b| *b == first)
            {
                None => return None,
                Some(p) => {
                    let start = i + p - self.anchor;
                    if self.matches_at(hay, start) {
                        return Some(start);
                    }
                    i += p + 1;
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_rejects() {
        assert!(Pattern::parse("48 8B ?? 05").is_ok());
        assert!(Pattern::parse("48 ? 8B 05").is_ok());
        assert_eq!(
            Pattern::parse("48 8G 05"),
            Err(PatternError::BadToken("8G".into()))
        );
        assert_eq!(
            Pattern::parse("488B 05"),
            Err(PatternError::BadToken("488B".into()))
        );
        assert_eq!(Pattern::parse("48 ?? ?? 05"), Err(PatternError::TooVague));
        assert_eq!(Pattern::parse(""), Err(PatternError::TooVague));
        let long = vec!["90"; MAX_LEN + 1].join(" ");
        assert_eq!(Pattern::parse(&long), Err(PatternError::TooLong));
    }

    #[test]
    fn finds_with_wildcards() {
        let p = Pattern::parse("48 8B ?? 05").unwrap();
        assert_eq!(p.find(&[0, 0x48, 0x8b, 0x77, 0x05, 1]), Some(1));
        assert_eq!(p.find(&[0x48, 0x8b, 0x77, 0x06, 0x48, 0x8b, 0, 5]), Some(4));
        assert_eq!(p.find(&[0x48, 0x8b, 0x77]), None);
        assert_eq!(p.find(&[0x48, 0x8b, 0x77, 0x06]), None);
    }

    #[test]
    fn leading_wildcard_anchor() {
        let p = Pattern::parse("?? ?? AA BB CC").unwrap();
        assert_eq!(p.find(&[0xaa, 0xbb, 0xcc]), None);
        assert_eq!(p.find(&[1, 2, 0xaa, 0xbb, 0xcc]), Some(0));
        assert_eq!(p.find(&[9, 1, 2, 0xaa, 0xbb, 0xcc]), Some(1));
        assert_eq!(p.find(&[0xaa, 1, 2, 0xaa, 0xbb, 0xcc]), Some(1));
    }

    #[test]
    fn match_at_very_end() {
        let p = Pattern::parse("01 02 03").unwrap();
        assert_eq!(p.find(&[0, 0, 1, 2, 3]), Some(2));
        assert_eq!(p.find(&[1, 2, 1, 2, 3]), Some(2));
    }
}
