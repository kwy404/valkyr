//! The install receipt: every file and system entry the installer created,
//! so uninstall removes exactly those and nothing else.

use crate::manifest::{safe_relative_path, sha256_file};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// File name of the receipt inside the install directory.
pub const RECEIPT_NAME: &str = "valkyr-install.json";

/// What one install created.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    /// Product id, always `valkyr`.
    pub product: String,
    /// Installed release version.
    pub version: String,
    /// Target triple of the installed binaries.
    pub target: String,
    /// Selected components.
    pub components: Vec<String>,
    /// Files, relative to the install directory.
    pub files: Vec<ReceiptFile>,
    /// Directories the installer created, relative, parents first.
    pub dirs: Vec<String>,
    /// System integration entries outside the install directory.
    #[serde(default)]
    pub extras: Vec<Extra>,
}

/// One installed file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptFile {
    /// Relative `/` separated path.
    pub path: String,
    /// SHA-256 at install time.
    pub sha256: String,
    /// Size at install time.
    pub size: u64,
}

/// A system entry created outside the install directory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Extra {
    /// A symbolic link (for example in `~/.local/bin`).
    Symlink {
        /// Link location.
        path: PathBuf,
        /// What it points to.
        target: PathBuf,
    },
    /// A Start menu shortcut or desktop entry file.
    Shortcut {
        /// Shortcut file.
        path: PathBuf,
    },
    /// An HKCU registry key (Windows Add/Remove Programs entry).
    RegistryKey {
        /// Key path below HKEY_CURRENT_USER.
        key: String,
    },
    /// A directory appended to the user PATH.
    UserPath {
        /// The directory.
        dir: PathBuf,
    },
}

/// Result of an uninstall.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct UninstallReport {
    /// Files removed.
    pub removed: usize,
    /// Recorded files that were already gone.
    pub missing: usize,
    /// Recorded directories kept because they hold foreign files.
    pub kept_dirs: Vec<PathBuf>,
    /// Problems that did not stop the uninstall.
    pub warnings: Vec<String>,
}

impl Receipt {
    /// Reads the receipt of an install directory, if any.
    pub fn load(dir: &Path) -> Option<Receipt> {
        let bytes = std::fs::read(dir.join(RECEIPT_NAME)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    /// Writes the receipt into the install directory.
    ///
    /// # Errors
    /// I/O errors.
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        let tmp = dir.join(format!("{RECEIPT_NAME}.part"));
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, dir.join(RECEIPT_NAME))
    }

    /// Recorded file entry for a path.
    pub fn file(&self, path: &str) -> Option<&ReceiptFile> {
        self.files.iter().find(|f| f.path == path)
    }

    /// Records a directory (relative) if it is not recorded yet.
    pub fn add_dir(&mut self, rel: &str) {
        if !self.dirs.iter().any(|d| d == rel) {
            self.dirs.push(rel.to_string());
        }
    }

    /// Records a file, replacing an older entry for the same path.
    pub fn add_file(&mut self, file: ReceiptFile) {
        self.files.retain(|f| f.path != file.path);
        self.files.push(file);
    }

    /// Records a file already on disk.
    ///
    /// # Errors
    /// I/O errors while hashing.
    pub fn record_existing(&mut self, dir: &Path, rel: &str) -> std::io::Result<()> {
        let (size, sha256) = sha256_file(&dir.join(rel))?;
        self.add_file(ReceiptFile {
            path: rel.to_string(),
            sha256,
            size,
        });
        Ok(())
    }
}

/// Removes everything a receipt lists from `dir`: recorded files, then
/// recorded directories that are empty afterwards, then the receipt, then
/// `dir` itself when empty. Files the receipt does not list are never
/// touched. `remove_extra` handles system entries (registry, shortcuts,
/// PATH); symbolic links are handled here.
pub fn uninstall(
    dir: &Path,
    receipt: &Receipt,
    skip: &[&str],
    mut remove_extra: impl FnMut(&Extra) -> Result<(), String>,
) -> UninstallReport {
    let mut report = UninstallReport::default();
    for extra in &receipt.extras {
        let r = match extra {
            Extra::Symlink { path, target } => remove_symlink(path, target),
            other => remove_extra(other),
        };
        if let Err(e) = r {
            report.warnings.push(e);
        }
    }
    for f in &receipt.files {
        if !safe_relative_path(&f.path) {
            report
                .warnings
                .push(format!("skipped unsafe path {}", f.path));
            continue;
        }
        if skip.contains(&f.path.as_str()) {
            continue;
        }
        let p = dir.join(&f.path);
        match std::fs::remove_file(&p) {
            Ok(()) => report.removed += 1,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => report.missing += 1,
            Err(e) => report.warnings.push(format!("{}: {e}", p.display())),
        }
    }
    let _ = std::fs::remove_file(dir.join(RECEIPT_NAME));
    let mut dirs: Vec<&String> = receipt
        .dirs
        .iter()
        .filter(|d| safe_relative_path(d))
        .collect();
    // Deepest first.
    dirs.sort_by_key(|d| std::cmp::Reverse(d.matches('/').count()));
    for d in dirs {
        let p = dir.join(d);
        if p.exists() && std::fs::remove_dir(&p).is_err() {
            report.kept_dirs.push(p);
        }
    }
    if skip.is_empty() && std::fs::remove_dir(dir).is_err() && dir.exists() {
        report.kept_dirs.push(dir.to_path_buf());
    }
    report
}

fn remove_symlink(path: &Path, target: &Path) -> Result<(), String> {
    match std::fs::read_link(path) {
        Ok(t) if t == target => {
            std::fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))
        }
        Ok(_) => Err(format!(
            "{} now points elsewhere; left in place",
            path.display()
        )),
        Err(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    #[test]
    fn uninstall_removes_only_recorded_files() {
        let tmp = TempDir::new("receipt-uninstall");
        let dir = tmp.path().join("valkyr");
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::write(dir.join("bin/valkyr"), b"cli").unwrap();
        std::fs::write(dir.join("lib/libvalkyr_ffi.a"), b"lib").unwrap();
        // A file the user added afterwards.
        std::fs::write(dir.join("lib/notes.txt"), b"mine").unwrap();
        let mut r = Receipt {
            product: "valkyr".into(),
            version: "1.0.0".into(),
            ..Receipt::default()
        };
        r.add_dir("bin");
        r.add_dir("lib");
        r.record_existing(&dir, "bin/valkyr").unwrap();
        r.record_existing(&dir, "lib/libvalkyr_ffi.a").unwrap();
        r.files.push(ReceiptFile {
            path: "bin/gone".into(),
            sha256: "00".repeat(32),
            size: 0,
        });
        r.files.push(ReceiptFile {
            path: "../outside.txt".into(),
            sha256: "00".repeat(32),
            size: 0,
        });
        std::fs::write(tmp.path().join("outside.txt"), b"keep").unwrap();
        r.extras.push(Extra::RegistryKey { key: "X".into() });
        r.save(&dir).unwrap();

        let loaded = Receipt::load(&dir).unwrap();
        assert_eq!(loaded, r);
        let mut extras = Vec::new();
        let rep = uninstall(&dir, &loaded, &[], |e| {
            extras.push(e.clone());
            Ok(())
        });
        assert_eq!(rep.removed, 2);
        assert_eq!(rep.missing, 1);
        assert_eq!(rep.warnings.len(), 1);
        assert_eq!(extras, vec![Extra::RegistryKey { key: "X".into() }]);
        assert!(!dir.join("bin").exists());
        assert!(dir.join("lib/notes.txt").exists());
        assert!(tmp.path().join("outside.txt").exists());
        assert!(!dir.join(RECEIPT_NAME).exists());
        assert!(rep.kept_dirs.contains(&dir.join("lib")));
    }
}
