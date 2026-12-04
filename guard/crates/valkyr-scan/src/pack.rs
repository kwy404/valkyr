//! Signed signature packs.
//!
//! Detection data (known tool process names, window classes, byte
//! patterns, abused drivers, benign handle holders, the studio's module
//! allowlist and the exports to watch) is not compiled into the game. It
//! arrives as a pack signed by the studio, so the server can update it
//! without a game patch, and a cheat cannot edit it on disk.
//!
//! Wire format (little endian):
//!
//! ```text
//! "VKPK" | format u8 = 1 | 3 zero bytes | version u64 | body_len u32 |
//! body (JSON, body_len bytes) | Ed25519 signature (64 bytes)
//! ```
//!
//! The signature covers `"valkyr-scan-pack-v1\0"`, the 20 byte header and
//! the body. Versions only move forward: a [`PackSlot`] refuses a pack
//! older than the one it holds, so an old pack cannot be replayed to undo
//! a new signature.

use crate::pattern::{Pattern, PatternError};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MAGIC: &[u8; 4] = b"VKPK";
const FORMAT: u8 = 1;
const HEADER: usize = 20;
const CONTEXT: &[u8] = b"valkyr-scan-pack-v1\0";
/// Largest body accepted.
pub const MAX_BODY: usize = 1 << 20;
/// Most tool entries.
pub const MAX_TOOLS: usize = 1024;
/// Most byte patterns over all tools.
pub const MAX_PATTERNS: usize = 2048;
/// Longest name accepted in any list.
pub const MAX_NAME: usize = 128;

/// A known cheat tool.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolSig {
    /// Stable id reported as the finding subject, for example
    /// `tool.cheat_engine`.
    pub id: String,
    /// Process file names, case insensitive.
    #[serde(default)]
    pub processes: Vec<String>,
    /// Window class names, case insensitive.
    #[serde(default)]
    pub window_classes: Vec<String>,
    /// Byte patterns searched in executable memory of the game process.
    #[serde(default)]
    pub patterns: Vec<String>,
    /// Weight of a match, default from the signal.
    #[serde(default)]
    pub weight: Option<f64>,
}

/// A known driver (cheat tool driver or a vulnerable driver abused to
/// reach the kernel).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DriverSig {
    /// Stable id, for example `driver.iqvw64e`.
    pub id: String,
    /// Driver file names, case insensitive.
    #[serde(default)]
    pub files: Vec<String>,
    /// Service names, case insensitive.
    #[serde(default)]
    pub services: Vec<String>,
    /// Weight of a match.
    #[serde(default)]
    pub weight: Option<f64>,
}

/// The signed content of a pack.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PackBody {
    /// Monotonic version; must equal the header version.
    pub version: u64,
    /// Unix milliseconds when the pack was issued.
    pub issued_ms: u64,
    /// Unix milliseconds after which the pack is stale.
    pub expires_ms: u64,
    /// Known tools.
    #[serde(default)]
    pub tools: Vec<ToolSig>,
    /// Known drivers.
    #[serde(default)]
    pub drivers: Vec<DriverSig>,
    /// Process file names allowed to hold memory rights to the game.
    #[serde(default)]
    pub benign_handle_holders: Vec<String>,
    /// SHA-256 (hex) of unsigned modules the studio allows in the game.
    #[serde(default)]
    pub allowed_module_hashes: Vec<String>,
    /// File names of unsigned modules the studio allows (weaker than a
    /// hash; meant for mods the game loads itself).
    #[serde(default)]
    pub allowed_module_names: Vec<String>,
    /// Exports whose prologues are watched, as `module.dll!Function`.
    #[serde(default)]
    pub watched_exports: Vec<String>,
}

/// Why a pack was rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackError {
    /// Too short, bad magic, bad format or length mismatch.
    Malformed,
    /// No pinned key verifies the signature.
    BadSignature,
    /// The body is not valid JSON for [`PackBody`].
    BadBody(String),
    /// Header and body versions differ.
    VersionMismatch,
    /// A list is too long or a name too long or empty.
    Limits(&'static str),
    /// An id contains characters outside `a-z 0-9 . _ -`.
    BadId(String),
    /// A byte pattern does not parse.
    BadPattern(String, PatternError),
    /// Older than the pack already installed.
    Rollback {
        /// Version installed.
        have: u64,
        /// Version offered.
        offered: u64,
    },
}

/// A verified pack, ready for matching.
#[derive(Clone, Debug)]
pub struct Pack {
    body: PackBody,
    digest: [u8; 32],
    patterns: Vec<(usize, Pattern)>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}

fn lower_all(v: &mut [String]) -> Result<(), PackError> {
    for s in v.iter_mut() {
        if s.is_empty() || s.len() > MAX_NAME {
            return Err(PackError::Limits("name length"));
        }
        *s = s.to_ascii_lowercase();
    }
    Ok(())
}

impl Pack {
    /// Seals a body with the studio key. Used by the pack build tooling.
    pub fn seal(body: &PackBody, key: &SigningKey) -> Vec<u8> {
        let json = serde_json::to_vec(body).expect("pack body serializes");
        let mut out = Vec::with_capacity(HEADER + json.len() + 64);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&[FORMAT, 0, 0, 0]);
        out.extend_from_slice(&body.version.to_le_bytes());
        out.extend_from_slice(&(json.len() as u32).to_le_bytes());
        out.extend_from_slice(&json);
        let mut msg = CONTEXT.to_vec();
        msg.extend_from_slice(&out);
        let sig = key.sign(&msg);
        out.extend_from_slice(&sig.to_bytes());
        out
    }

    /// Verifies and parses a pack against the pinned keys.
    pub fn open(bytes: &[u8], pinned: &[VerifyingKey]) -> Result<Pack, PackError> {
        if bytes.len() < HEADER + 64
            || &bytes[..4] != MAGIC
            || bytes[4] != FORMAT
            || bytes[5..8] != [0, 0, 0]
        {
            return Err(PackError::Malformed);
        }
        let version =
            u64::from_le_bytes(bytes[8..16].try_into().map_err(|_| PackError::Malformed)?);
        let len = u32::from_le_bytes(bytes[16..20].try_into().map_err(|_| PackError::Malformed)?)
            as usize;
        if len > MAX_BODY || bytes.len() != HEADER + len + 64 {
            return Err(PackError::Malformed);
        }
        let signed = &bytes[..HEADER + len];
        let sig = Signature::from_bytes(
            bytes[HEADER + len..]
                .try_into()
                .map_err(|_| PackError::Malformed)?,
        );
        let mut msg = CONTEXT.to_vec();
        msg.extend_from_slice(signed);
        if !pinned.iter().any(|k| k.verify(&msg, &sig).is_ok()) {
            return Err(PackError::BadSignature);
        }
        let mut body: PackBody = serde_json::from_slice(&bytes[HEADER..HEADER + len])
            .map_err(|e| PackError::BadBody(e.to_string()))?;
        if body.version != version {
            return Err(PackError::VersionMismatch);
        }
        if body.tools.len() > MAX_TOOLS || body.drivers.len() > MAX_TOOLS {
            return Err(PackError::Limits("entries"));
        }
        let mut patterns = Vec::new();
        for (i, t) in body.tools.iter_mut().enumerate() {
            if !valid_id(&t.id) {
                return Err(PackError::BadId(t.id.clone()));
            }
            lower_all(&mut t.processes)?;
            lower_all(&mut t.window_classes)?;
            for p in &t.patterns {
                let parsed =
                    Pattern::parse(p).map_err(|e| PackError::BadPattern(t.id.clone(), e))?;
                patterns.push((i, parsed));
            }
        }
        if patterns.len() > MAX_PATTERNS {
            return Err(PackError::Limits("patterns"));
        }
        for d in body.drivers.iter_mut() {
            if !valid_id(&d.id) {
                return Err(PackError::BadId(d.id.clone()));
            }
            lower_all(&mut d.files)?;
            lower_all(&mut d.services)?;
        }
        lower_all(&mut body.benign_handle_holders)?;
        lower_all(&mut body.allowed_module_names)?;
        lower_all(&mut body.allowed_module_hashes)?;
        for w in body.watched_exports.iter_mut() {
            if w.len() > MAX_NAME || !w.contains('!') {
                return Err(PackError::Limits("watched export"));
            }
            // Module names are case insensitive, function names are not.
            if let Some((m, f)) = w.split_once('!') {
                *w = format!("{}!{}", m.to_ascii_lowercase(), f);
            }
        }
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        Ok(Pack {
            body,
            digest,
            patterns,
        })
    }

    /// The parsed body.
    pub fn body(&self) -> &PackBody {
        &self.body
    }

    /// Pack version.
    pub fn version(&self) -> u64 {
        self.body.version
    }

    /// SHA-256 of the whole signed pack, reported in the stream hello.
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }

    /// True once `now_ms` (Unix milliseconds) is past the expiry.
    pub fn is_expired(&self, now_ms: u64) -> bool {
        now_ms > self.body.expires_ms
    }

    /// The tool whose process list contains `file_name`.
    pub fn tool_for_process(&self, file_name: &str) -> Option<&ToolSig> {
        let n = file_name.to_ascii_lowercase();
        self.body.tools.iter().find(|t| t.processes.contains(&n))
    }

    /// The tool whose window classes contain `class`.
    pub fn tool_for_window(&self, class: &str) -> Option<&ToolSig> {
        let n = class.to_ascii_lowercase();
        self.body
            .tools
            .iter()
            .find(|t| t.window_classes.contains(&n))
    }

    /// The driver entry matching a file or service name.
    pub fn driver(&self, name: &str) -> Option<&DriverSig> {
        let n = name.to_ascii_lowercase();
        self.body
            .drivers
            .iter()
            .find(|d| d.files.contains(&n) || d.services.contains(&n))
    }

    /// True when `file_name` may hold memory rights to the game.
    pub fn is_benign_holder(&self, file_name: &str) -> bool {
        self.body
            .benign_handle_holders
            .contains(&file_name.to_ascii_lowercase())
    }

    /// True when an unsigned module is allowed by name or by hash.
    pub fn module_allowed(&self, file_name: &str, sha256_hex: Option<&str>) -> bool {
        self.body
            .allowed_module_names
            .contains(&file_name.to_ascii_lowercase())
            || sha256_hex.is_some_and(|h| {
                self.body
                    .allowed_module_hashes
                    .contains(&h.to_ascii_lowercase())
            })
    }

    /// Byte patterns with the tool they belong to.
    pub fn patterns(&self) -> impl Iterator<Item = (&ToolSig, &Pattern)> {
        self.patterns.iter().map(|(i, p)| (&self.body.tools[*i], p))
    }

    /// Exports to watch, split into (module, function).
    pub fn watched_exports(&self) -> impl Iterator<Item = (&str, &str)> {
        self.body
            .watched_exports
            .iter()
            .filter_map(|w| w.split_once('!'))
    }
}

/// Holds the installed pack and enforces monotonic versions.
#[derive(Debug)]
pub struct PackSlot {
    pinned: Vec<VerifyingKey>,
    current: Option<Pack>,
}

impl PackSlot {
    /// An empty slot that accepts packs signed by one of `pinned`.
    pub fn new(pinned: Vec<VerifyingKey>) -> Self {
        PackSlot {
            pinned,
            current: None,
        }
    }

    /// Offers a pack. Returns `Ok(true)` when it replaced the current one,
    /// `Ok(false)` when it is the same version.
    pub fn offer(&mut self, bytes: &[u8]) -> Result<bool, PackError> {
        let pack = Pack::open(bytes, &self.pinned)?;
        if let Some(cur) = &self.current {
            if pack.version() < cur.version() {
                return Err(PackError::Rollback {
                    have: cur.version(),
                    offered: pack.version(),
                });
            }
            if pack.version() == cur.version() {
                return Ok(false);
            }
        }
        self.current = Some(pack);
        Ok(true)
    }

    /// The installed pack.
    pub fn current(&self) -> Option<&Pack> {
        self.current.as_ref()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn key(n: u8) -> SigningKey {
        SigningKey::from_bytes(&[n; 32])
    }

    pub(crate) fn body(version: u64) -> PackBody {
        PackBody {
            version,
            issued_ms: 1,
            expires_ms: 1000,
            tools: vec![ToolSig {
                id: "tool.example".into(),
                processes: vec!["ExampleTool.exe".into()],
                window_classes: vec!["ExampleToolWindow".into()],
                patterns: vec!["DE AD ?? EF".into()],
                weight: Some(0.5),
            }],
            drivers: vec![DriverSig {
                id: "driver.example".into(),
                files: vec!["example.sys".into()],
                services: vec!["ExampleSvc".into()],
                weight: None,
            }],
            benign_handle_holders: vec!["csrss.exe".into()],
            allowed_module_hashes: vec!["AB".repeat(32)],
            allowed_module_names: vec!["ModLoader.dll".into()],
            watched_exports: vec!["NTDLL.dll!NtReadVirtualMemory".into()],
        }
    }

    #[test]
    fn seal_open_and_match() {
        let k = key(1);
        let p = Pack::open(&Pack::seal(&body(3), &k), &[k.verifying_key()]).unwrap();
        assert_eq!(p.version(), 3);
        assert_eq!(
            p.tool_for_process("exampletool.EXE").unwrap().id,
            "tool.example"
        );
        assert!(p.tool_for_window("exampletoolwindow").is_some());
        assert_eq!(p.driver("EXAMPLE.SYS").unwrap().id, "driver.example");
        assert!(p.driver("examplesvc").is_some());
        assert!(p.is_benign_holder("CSRSS.EXE"));
        assert!(p.module_allowed("modloader.dll", None));
        assert!(p.module_allowed("x.dll", Some(&"ab".repeat(32))));
        assert!(!p.module_allowed("x.dll", Some(&"cd".repeat(32))));
        assert_eq!(p.patterns().count(), 1);
        assert_eq!(
            p.watched_exports().next(),
            Some(("ntdll.dll", "NtReadVirtualMemory"))
        );
        assert!(!p.is_expired(1000) && p.is_expired(1001));
    }

    #[test]
    fn rejects_tampering_and_wrong_keys() {
        let k = key(1);
        let mut b = Pack::seal(&body(3), &k);
        assert_eq!(
            Pack::open(&b, &[key(2).verifying_key()]).unwrap_err(),
            PackError::BadSignature
        );
        let n = b.len();
        b[n - 70] ^= 1;
        assert_eq!(
            Pack::open(&b, &[k.verifying_key()]).unwrap_err(),
            PackError::BadSignature
        );
        assert_eq!(
            Pack::open(&b[..30], &[k.verifying_key()]).unwrap_err(),
            PackError::Malformed
        );
        let mut v = Pack::seal(&body(3), &k);
        v[8] = 4;
        assert_eq!(
            Pack::open(&v, &[k.verifying_key()]).unwrap_err(),
            PackError::BadSignature
        );
    }

    #[test]
    fn validates_content() {
        let k = key(1);
        let mut b = body(1);
        b.tools[0].patterns = vec!["?? ?? 01".into()];
        assert!(matches!(
            Pack::open(&Pack::seal(&b, &k), &[k.verifying_key()]),
            Err(PackError::BadPattern(_, _))
        ));
        let mut b = body(1);
        b.tools[0].id = "Tool X".into();
        assert!(matches!(
            Pack::open(&Pack::seal(&b, &k), &[k.verifying_key()]),
            Err(PackError::BadId(_))
        ));
        let mut b = body(1);
        b.watched_exports = vec!["nobang".into()];
        assert!(matches!(
            Pack::open(&Pack::seal(&b, &k), &[k.verifying_key()]),
            Err(PackError::Limits(_))
        ));
        // Header says 2, body says 1.
        let mut sealed = Pack::seal(&body(1), &k);
        sealed[8] = 2;
        let len = sealed.len();
        let mut msg = CONTEXT.to_vec();
        msg.extend_from_slice(&sealed[..len - 64]);
        let sig = k.sign(&msg).to_bytes();
        sealed[len - 64..].copy_from_slice(&sig);
        assert_eq!(
            Pack::open(&sealed, &[k.verifying_key()]).unwrap_err(),
            PackError::VersionMismatch
        );
    }

    #[test]
    fn slot_is_monotonic() {
        let k = key(1);
        let mut slot = PackSlot::new(vec![k.verifying_key()]);
        assert_eq!(slot.offer(&Pack::seal(&body(5), &k)), Ok(true));
        assert_eq!(slot.offer(&Pack::seal(&body(5), &k)), Ok(false));
        assert_eq!(
            slot.offer(&Pack::seal(&body(4), &k)),
            Err(PackError::Rollback {
                have: 5,
                offered: 4
            })
        );
        assert_eq!(slot.offer(&Pack::seal(&body(6), &k)), Ok(true));
        assert_eq!(slot.current().unwrap().version(), 6);
    }

    #[test]
    fn example_pack_parses() {
        let k = key(9);
        let b: PackBody = serde_json::from_str(include_str!("../packs/example-pack.json")).unwrap();
        let p = Pack::open(&Pack::seal(&b, &k), &[k.verifying_key()]).unwrap();
        assert!(p.body().tools.len() >= 3);
        assert!(p.driver("iqvw64e.sys").is_some());
    }
}
