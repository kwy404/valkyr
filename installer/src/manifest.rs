//! The release manifest: which files make up a release, their size,
//! SHA-256, target and component, and the ed25519 signature over the exact
//! manifest bytes.
//!
//! ```json
//! {
//!   "version": "0.2.0",
//!   "files": [
//!     { "path": "bin/valkyr-server.exe", "size": 123, "sha256": "...",
//!       "target": "x86_64-pc-windows-msvc", "component": "server",
//!       "asset": "payload-x86_64-pc-windows-msvc-bin.valkyr-server.exe" }
//!   ]
//! }
//! ```
//!
//! The signature (`manifest.json.sig`) is the 64 byte ed25519 signature of
//! the manifest file bytes, written as 128 hex digits.

use crate::hex;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;
use std::io::Read;
use std::path::Path;

/// Target value of files that suit every platform (licenses, headers).
pub const ANY_TARGET: &str = "any";

/// A parsed, validated release manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// Release version without the leading `v`.
    pub version: String,
    /// Files of every target and component.
    pub files: Vec<FileEntry>,
}

/// One file of a release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    /// Install path relative to the install directory, `/` separated.
    pub path: String,
    /// Size in bytes.
    pub size: u64,
    /// SHA-256 of the content, lower case hex.
    pub sha256: String,
    /// Rust target triple, or `any`.
    pub target: String,
    /// Component id: `base`, `server`, `cli`, `sdk` or `dashboard`.
    pub component: String,
    /// Release asset holding the content (defaults to a name derived from
    /// target and path, see [`FileEntry::asset_name`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset: Option<String>,
    /// Marks an executable (sets the execute bits on Unix).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exec: bool,
}

impl FileEntry {
    /// Name of the release asset that holds this file.
    pub fn asset_name(&self) -> String {
        self.asset
            .clone()
            .unwrap_or_else(|| format!("payload-{}-{}", self.target, self.path.replace('/', ".")))
    }
}

/// Why a manifest or a file was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyError {
    /// The manifest is not valid JSON or misses fields.
    Parse(String),
    /// A field holds an unsafe or malformed value.
    Invalid(String),
    /// No signature was supplied but one is required.
    MissingSignature,
    /// The signature does not match any trusted key.
    BadSignature,
    /// No trusted key is compiled in and unsigned manifests are not allowed.
    NoTrustedKey,
    /// A file has the wrong size.
    Size {
        /// Install path.
        path: String,
        /// Size from the manifest.
        expected: u64,
        /// Size found.
        actual: u64,
    },
    /// A file has the wrong SHA-256.
    Hash {
        /// Install path.
        path: String,
    },
    /// A file could not be read.
    Io(String),
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VerifyError::Parse(m) => write!(f, "manifest is malformed: {m}"),
            VerifyError::Invalid(m) => write!(f, "manifest is invalid: {m}"),
            VerifyError::MissingSignature => write!(f, "manifest signature is missing"),
            VerifyError::BadSignature => write!(f, "manifest signature is not valid"),
            VerifyError::NoTrustedKey => write!(
                f,
                "this build has no release key; pass --allow-unsigned to accept unsigned manifests"
            ),
            VerifyError::Size {
                path,
                expected,
                actual,
            } => write!(f, "{path}: expected {expected} bytes, found {actual}"),
            VerifyError::Hash { path } => write!(f, "{path}: SHA-256 does not match the manifest"),
            VerifyError::Io(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for VerifyError {}

/// Checks that a manifest path is relative, `/` separated and stays inside
/// the install directory.
pub fn safe_relative_path(p: &str) -> bool {
    !p.is_empty()
        && p.len() < 512
        && !p.starts_with('/')
        && !p.contains('\\')
        && !p.contains(':')
        && !p.contains('\0')
        && p.split('/')
            .all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

impl Manifest {
    /// Parses and validates manifest bytes (no signature check).
    ///
    /// # Errors
    /// Malformed JSON, unsafe paths, bad hashes, duplicate paths.
    pub fn parse(bytes: &[u8]) -> Result<Manifest, VerifyError> {
        let m: Manifest =
            serde_json::from_slice(bytes).map_err(|e| VerifyError::Parse(e.to_string()))?;
        m.validate()?;
        Ok(m)
    }

    fn validate(&self) -> Result<(), VerifyError> {
        let bad = |m: String| Err(VerifyError::Invalid(m));
        if self.version.is_empty()
            || self.version.len() > 64
            || !self
                .version
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || ".-+".contains(c))
        {
            return bad(format!("version {:?}", self.version));
        }
        let mut seen = std::collections::BTreeSet::new();
        for f in &self.files {
            if !safe_relative_path(&f.path) {
                return bad(format!("unsafe path {:?}", f.path));
            }
            if f.sha256.len() != 64 || hex::decode(&f.sha256).is_none() {
                return bad(format!("{}: sha256 must be 64 hex digits", f.path));
            }
            if f.component.is_empty() || f.target.is_empty() {
                return bad(format!("{}: component and target are required", f.path));
            }
            let asset = f.asset_name();
            if asset.contains('/') || asset.contains('\\') || asset.starts_with('.') {
                return bad(format!("{}: unsafe asset name", f.path));
            }
            if !seen.insert((f.target.as_str(), f.path.as_str())) {
                return bad(format!("{} listed twice for {}", f.path, f.target));
            }
        }
        Ok(())
    }

    /// Files for one target (plus target independent files).
    pub fn files_for(&self, target: &str) -> Vec<&FileEntry> {
        self.files
            .iter()
            .filter(|f| f.target == target || f.target == ANY_TARGET)
            .collect()
    }

    /// Components present for a target, in a stable display order.
    pub fn components_for(&self, target: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for f in self.files_for(target) {
            if !out.contains(&f.component) {
                out.push(f.component.clone());
            }
        }
        out.sort_by_key(|c| component_rank(c));
        out
    }

    /// Total bytes of the selected components for a target.
    pub fn size_of(&self, target: &str, components: &[String]) -> u64 {
        self.files_for(target)
            .iter()
            .filter(|f| components.contains(&f.component))
            .map(|f| f.size)
            .sum()
    }
}

fn component_rank(c: &str) -> usize {
    ["base", "server", "cli", "sdk", "dashboard"]
        .iter()
        .position(|x| *x == c)
        .unwrap_or(99)
}

/// Parses a signature file: 128 hex digits (whitespace ignored).
pub fn parse_signature(text: &[u8]) -> Option<Signature> {
    let s = std::str::from_utf8(text).ok()?;
    let compact: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = hex::decode_array::<64>(&compact)?;
    Some(Signature::from_bytes(&bytes))
}

/// Verifies the signature (when keys are trusted) and parses the manifest.
///
/// With at least one trusted key a valid signature is mandatory. With no
/// trusted key the manifest is accepted only when `allow_unsigned` is set;
/// file hashes are still enforced in that case.
///
/// # Errors
/// See [`VerifyError`].
pub fn verify_manifest(
    bytes: &[u8],
    signature: Option<&[u8]>,
    keys: &[VerifyingKey],
    allow_unsigned: bool,
) -> Result<Manifest, VerifyError> {
    if keys.is_empty() {
        if !allow_unsigned {
            return Err(VerifyError::NoTrustedKey);
        }
    } else {
        let sig = signature.ok_or(VerifyError::MissingSignature)?;
        let sig = parse_signature(sig).ok_or(VerifyError::BadSignature)?;
        if !keys.iter().any(|k| k.verify_strict(bytes, &sig).is_ok()) {
            return Err(VerifyError::BadSignature);
        }
    }
    Manifest::parse(bytes)
}

/// Streams a file through SHA-256, returning its size and hex digest.
///
/// # Errors
/// I/O errors.
pub fn sha256_file(path: &Path) -> std::io::Result<(u64, String)> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut n = 0u64;
    loop {
        let r = f.read(&mut buf)?;
        if r == 0 {
            break;
        }
        h.update(&buf[..r]);
        n += r as u64;
    }
    Ok((n, hex::encode(&h.finalize())))
}

/// Checks a file on disk against its manifest entry.
///
/// # Errors
/// Wrong size, wrong hash or unreadable file.
pub fn verify_file(path: &Path, entry: &FileEntry) -> Result<(), VerifyError> {
    let (size, digest) =
        sha256_file(path).map_err(|e| VerifyError::Io(format!("{}: {e}", path.display())))?;
    if size != entry.size {
        return Err(VerifyError::Size {
            path: entry.path.clone(),
            expected: entry.size,
            actual: size,
        });
    }
    if !digest.eq_ignore_ascii_case(&entry.sha256) {
        return Err(VerifyError::Hash {
            path: entry.path.clone(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::tests_support::{dev_signing_key, sign_hex};

    fn sample(dir: &Path) -> Vec<u8> {
        std::fs::write(dir.join("a.txt"), b"hello").unwrap();
        let (size, sha) = sha256_file(&dir.join("a.txt")).unwrap();
        let m = Manifest {
            version: "1.2.3".into(),
            files: vec![FileEntry {
                path: "a.txt".into(),
                size,
                sha256: sha,
                target: ANY_TARGET.into(),
                component: "base".into(),
                asset: None,
                exec: false,
            }],
        };
        serde_json::to_vec_pretty(&m).unwrap()
    }

    #[test]
    fn good_manifest_and_file_verify() {
        let dir = crate::testutil::TempDir::new("manifest-good");
        let bytes = sample(dir.path());
        let key = dev_signing_key();
        let sig = sign_hex(&key, &bytes);
        let m =
            verify_manifest(&bytes, Some(sig.as_bytes()), &[key.verifying_key()], false).unwrap();
        assert_eq!(m.version, "1.2.3");
        verify_file(&dir.path().join("a.txt"), &m.files[0]).unwrap();
    }

    #[test]
    fn tampered_file_is_rejected() {
        let dir = crate::testutil::TempDir::new("manifest-tamper");
        let bytes = sample(dir.path());
        let m = Manifest::parse(&bytes).unwrap();
        std::fs::write(dir.path().join("a.txt"), b"hellp").unwrap();
        assert_eq!(
            verify_file(&dir.path().join("a.txt"), &m.files[0]),
            Err(VerifyError::Hash {
                path: "a.txt".into()
            })
        );
        std::fs::write(dir.path().join("a.txt"), b"hello!").unwrap();
        assert!(matches!(
            verify_file(&dir.path().join("a.txt"), &m.files[0]),
            Err(VerifyError::Size { .. })
        ));
    }

    #[test]
    fn bad_signature_is_rejected() {
        let dir = crate::testutil::TempDir::new("manifest-badsig");
        let bytes = sample(dir.path());
        let key = dev_signing_key();
        let keys = [key.verifying_key()];
        let sig = sign_hex(&key, &bytes);
        // Manifest changed after signing.
        let mut tampered = bytes.clone();
        let pos = tampered.iter().position(|b| *b == b'3').unwrap();
        tampered[pos] = b'4';
        assert_eq!(
            verify_manifest(&tampered, Some(sig.as_bytes()), &keys, false),
            Err(VerifyError::BadSignature)
        );
        // Signature from another key.
        let other = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let sig2 = sign_hex(&other, &bytes);
        assert_eq!(
            verify_manifest(&bytes, Some(sig2.as_bytes()), &keys, false),
            Err(VerifyError::BadSignature)
        );
        // Garbage and missing signatures.
        assert_eq!(
            verify_manifest(&bytes, Some(b"zz"), &keys, false),
            Err(VerifyError::BadSignature)
        );
        assert_eq!(
            verify_manifest(&bytes, None, &keys, true),
            Err(VerifyError::MissingSignature)
        );
        // No key compiled in.
        assert_eq!(
            verify_manifest(&bytes, None, &[], false),
            Err(VerifyError::NoTrustedKey)
        );
        assert!(verify_manifest(&bytes, None, &[], true).is_ok());
    }

    #[test]
    fn unsafe_paths_are_rejected() {
        for p in [
            "../x",
            "/etc/passwd",
            "a/../../b",
            "C:/x",
            "a\\b",
            "",
            "a//b",
        ] {
            assert!(!safe_relative_path(p), "{p}");
        }
        assert!(safe_relative_path("bin/valkyr.exe"));
        let json = br#"{"version":"1","files":[{"path":"../x","size":1,"sha256":"00","target":"any","component":"base"}]}"#;
        assert!(matches!(
            Manifest::parse(json),
            Err(VerifyError::Invalid(_))
        ));
    }
}
