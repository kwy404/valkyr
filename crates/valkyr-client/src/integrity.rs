//! File integrity manifests and in memory code hashing.
//!
//! A [`Manifest`] only covers the files the game explicitly lists, relative
//! to its install directory. Nothing else on disk is read.

use crate::hex::Hex32;
use crate::protocol::Encoder;
use crate::signals::Check;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// Domain separation string of [`Manifest::root_hash`].
pub const MANIFEST_DOMAIN: &str = "valkyr-manifest-v1";

/// One file of a manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Path relative to the game root, forward slashes, no `..`.
    pub path: String,
    /// File size in bytes.
    pub size: u64,
    /// SHA-256 of the file content.
    pub sha256: Hex32,
}

/// List of game files with their sizes and hashes.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Manifest {
    /// Entries, sorted by path.
    pub entries: Vec<Entry>,
}

/// A difference between a manifest and the files on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Mismatch {
    /// The file does not exist.
    Missing {
        /// Relative path.
        path: String,
    },
    /// The file exists but could not be read.
    Unreadable {
        /// Relative path.
        path: String,
    },
    /// The manifest entry has an absolute path or a `..` component.
    InvalidPath {
        /// Path as written in the manifest.
        path: String,
    },
    /// The size differs.
    SizeChanged {
        /// Relative path.
        path: String,
        /// Size in the manifest.
        expected: u64,
        /// Size on disk.
        actual: u64,
    },
    /// Same size, different content.
    HashChanged {
        /// Relative path.
        path: String,
    },
}

/// Normalizes a relative path: backslashes become `/`, empty and `.`
/// components are dropped. Returns `None` for absolute paths, drive
/// prefixes, `..` components or an empty result.
pub fn normalize_relative(p: &str) -> Option<String> {
    let p = p.replace('\\', "/");
    if p.starts_with('/') || p.contains(':') {
        return None;
    }
    let mut parts = Vec::new();
    for c in p.split('/') {
        match c {
            "" | "." => {}
            ".." => return None,
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

/// Size and SHA-256 of a file, streamed in 64 KiB chunks.
pub fn hash_file(path: &Path) -> io::Result<(u64, Hex32)> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut size: u64 = 0;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        size += n as u64;
    }
    Ok((size, Hex32(h.finalize().into())))
}

impl Manifest {
    /// Builds a manifest of the listed files under `root`. Paths are
    /// relative, with `/` or `\` separators; duplicates are merged. Fails on
    /// an invalid path or an unreadable file.
    pub fn build<P: AsRef<Path>, S: AsRef<str>>(root: P, files: &[S]) -> io::Result<Manifest> {
        let root = root.as_ref();
        let mut paths: Vec<String> = Vec::with_capacity(files.len());
        for f in files {
            let rel = normalize_relative(f.as_ref()).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("not a safe relative path: {}", f.as_ref()),
                )
            })?;
            paths.push(rel);
        }
        paths.sort();
        paths.dedup();
        let mut entries = Vec::with_capacity(paths.len());
        for rel in paths {
            let (size, sha256) = hash_file(&root.join(&rel))?;
            entries.push(Entry {
                path: rel,
                size,
                sha256,
            });
        }
        Ok(Manifest { entries })
    }

    /// Root hash: SHA-256 over frames (4 byte big endian length + bytes) of
    /// the domain `valkyr-manifest-v1`, the entry count (u64 big endian),
    /// then for each entry sorted by path: path (UTF-8), size (u64 big
    /// endian), sha256 (32 bytes).
    pub fn root_hash(&self) -> Hex32 {
        let mut sorted: Vec<&Entry> = self.entries.iter().collect();
        sorted.sort_by(|a, b| a.path.cmp(&b.path));
        let mut e = Encoder::new();
        e.bytes(MANIFEST_DOMAIN.as_bytes());
        e.u64(sorted.len() as u64);
        for entry in sorted {
            e.bytes(entry.path.as_bytes());
            e.u64(entry.size);
            e.bytes(&entry.sha256.0);
        }
        Hex32(Sha256::digest(e.finish()).into())
    }

    /// Compares the manifest with the files under `root`. An empty result
    /// means everything matches.
    pub fn verify<P: AsRef<Path>>(&self, root: P) -> Vec<Mismatch> {
        let root = root.as_ref();
        let mut out = Vec::new();
        for entry in &self.entries {
            let Some(rel) = normalize_relative(&entry.path) else {
                out.push(Mismatch::InvalidPath {
                    path: entry.path.clone(),
                });
                continue;
            };
            let full = root.join(&rel);
            let meta = match std::fs::metadata(&full) {
                Ok(m) if m.is_file() => m,
                Ok(_) => {
                    out.push(Mismatch::Missing { path: rel });
                    continue;
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    out.push(Mismatch::Missing { path: rel });
                    continue;
                }
                Err(_) => {
                    out.push(Mismatch::Unreadable { path: rel });
                    continue;
                }
            };
            if meta.len() != entry.size {
                out.push(Mismatch::SizeChanged {
                    path: rel,
                    expected: entry.size,
                    actual: meta.len(),
                });
                continue;
            }
            match hash_file(&full) {
                Ok((_, h)) if h == entry.sha256 => {}
                Ok(_) => out.push(Mismatch::HashChanged { path: rel }),
                Err(_) => out.push(Mismatch::Unreadable { path: rel }),
            }
        }
        out
    }

    /// Pretty JSON form.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("manifest serializes")
    }

    /// Parses the JSON form.
    pub fn from_json(s: &str) -> Result<Manifest, serde_json::Error> {
        serde_json::from_str(s)
    }
}

/// SHA-256 of the in memory code section of the main module, see
/// [`valkyr_sys::own_code_section`]. `None` where unsupported.
pub fn code_hash() -> Option<Hex32> {
    let (_, bytes) = valkyr_sys::own_code_section()?;
    Some(Hex32(Sha256::digest(&bytes).into()))
}

/// Records the code hash at startup and reports later drift.
#[derive(Debug, Clone, Default)]
pub struct CodeWatch {
    baseline: Option<Hex32>,
}

impl CodeWatch {
    /// Records the baseline now. Create it as early as possible.
    pub fn new() -> Self {
        CodeWatch {
            baseline: code_hash(),
        }
    }

    /// Creates a watch with a given baseline (for tests or a baseline
    /// computed elsewhere).
    pub fn with_baseline(baseline: Option<Hex32>) -> Self {
        CodeWatch { baseline }
    }

    /// Baseline hash, if the platform supports code hashing.
    pub fn baseline(&self) -> Option<Hex32> {
        self.baseline
    }

    /// Compares a current hash with the baseline.
    pub fn compare(&self, current: Option<Hex32>) -> Check {
        match (self.baseline, current) {
            (Some(b), Some(c)) if b == c => Check::Clear,
            (Some(_), Some(_)) => Check::Detected,
            _ => Check::Unsupported,
        }
    }

    /// Hashes the code section again and compares it with the baseline.
    pub fn check(&self) -> Check {
        if self.baseline.is_none() {
            return Check::Unsupported;
        }
        self.compare(code_hash())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "valkyr-client-test-{tag}-{}-{:x}",
            std::process::id(),
            crate::rng::entropy_u64()
        ));
        fs::create_dir_all(dir.join("data")).unwrap();
        dir
    }

    #[test]
    fn normalize() {
        assert_eq!(normalize_relative("a\\b/./c").as_deref(), Some("a/b/c"));
        assert_eq!(normalize_relative("a//b/").as_deref(), Some("a/b"));
        assert!(normalize_relative("../x").is_none());
        assert!(normalize_relative("/etc/passwd").is_none());
        assert!(normalize_relative("C:\\x").is_none());
        assert!(normalize_relative("").is_none());
        assert!(normalize_relative("./.").is_none());
    }

    #[test]
    fn build_verify_and_mismatches() {
        let dir = temp_dir("manifest");
        fs::write(dir.join("game.bin"), b"game binary").unwrap();
        fs::write(dir.join("data/level1.pak"), b"level one").unwrap();
        fs::write(dir.join("data/level2.pak"), b"level two").unwrap();
        fs::write(dir.join("unlisted.txt"), b"ignored").unwrap();

        let m = Manifest::build(
            &dir,
            &[
                "game.bin",
                "data\\level1.pak",
                "data/level2.pak",
                "game.bin",
            ],
        )
        .unwrap();
        assert_eq!(m.entries.len(), 3);
        assert_eq!(m.entries[0].path, "data/level1.pak");
        assert_eq!(m.entries[2].size, 11);
        assert!(m.verify(&dir).is_empty());

        let json = m.to_json();
        let back = Manifest::from_json(&json).unwrap();
        assert_eq!(back, m);
        assert_eq!(back.root_hash(), m.root_hash());

        let mut shuffled = m.clone();
        shuffled.entries.reverse();
        assert_eq!(shuffled.root_hash(), m.root_hash());

        fs::write(dir.join("data/level1.pak"), b"level ONE").unwrap();
        fs::write(dir.join("data/level2.pak"), b"longer level two").unwrap();
        fs::remove_file(dir.join("game.bin")).unwrap();
        let mut found = m.verify(&dir);
        found.sort_by_key(|x| format!("{x:?}"));
        assert_eq!(
            found,
            vec![
                Mismatch::HashChanged {
                    path: "data/level1.pak".into()
                },
                Mismatch::Missing {
                    path: "game.bin".into()
                },
                Mismatch::SizeChanged {
                    path: "data/level2.pak".into(),
                    expected: 9,
                    actual: 16
                },
            ]
        );

        let rebuilt = Manifest::build(&dir, &["data/level1.pak", "data/level2.pak"]).unwrap();
        assert_ne!(rebuilt.root_hash(), m.root_hash());

        let mut evil = m.clone();
        evil.entries[0].path = "../outside".into();
        assert!(evil.verify(&dir).contains(&Mismatch::InvalidPath {
            path: "../outside".into()
        }));
        assert!(Manifest::build(&dir, &["../x"]).is_err());
        assert!(Manifest::build(&dir, &["nope.bin"]).is_err());

        let j = serde_json::to_string(&Mismatch::Missing { path: "a".into() }).unwrap();
        assert_eq!(j, r#"{"kind":"missing","path":"a"}"#);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn code_watch() {
        let w = CodeWatch::new();
        if cfg!(any(windows, target_os = "linux")) {
            assert!(w.baseline().is_some());
            assert_ne!(w.check(), Check::Unsupported);
        } else {
            assert_eq!(w.check(), Check::Unsupported);
        }
        let fixed = CodeWatch::with_baseline(Some(Hex32([1; 32])));
        assert_eq!(fixed.compare(Some(Hex32([1; 32]))), Check::Clear);
        assert_eq!(fixed.compare(Some(Hex32([2; 32]))), Check::Detected);
        assert_eq!(fixed.compare(None), Check::Unsupported);
        assert_eq!(CodeWatch::default().check(), Check::Unsupported);
    }
}
