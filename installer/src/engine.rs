//! Install, repair, update and uninstall, driven by a verified manifest.
//!
//! Every file is written to `<path>.part`, checked against the manifest's
//! size and SHA-256, then renamed into place. Files already on disk with the
//! right hash are kept, so repair and update fetch only what changed.

use crate::manifest::{verify_file, FileEntry, Manifest};
use crate::platform::{self, Integration};
use crate::receipt::{self, Receipt, ReceiptFile, UninstallReport};
use crate::source::Source;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// What happened to a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Downloaded or copied, then verified.
    Fetched,
    /// Already present with the right hash.
    Unchanged,
    /// Removed (no longer part of the selection).
    Removed,
}

/// Progress events sent to the user interface.
#[derive(Clone, Debug, PartialEq)]
pub enum Progress {
    /// The plan: number of files and bytes to process.
    Start {
        /// Files in the selection.
        files: usize,
        /// Their total size.
        bytes: u64,
    },
    /// Work on a file begins.
    File {
        /// Position in the plan.
        index: usize,
        /// Install path.
        path: String,
        /// Size.
        size: u64,
    },
    /// Bytes processed (downloaded or verified).
    Bytes(u64),
    /// A file is finished.
    FileDone {
        /// Position in the plan (or usize::MAX for removals).
        index: usize,
        /// Install path.
        path: String,
        /// Result.
        outcome: Outcome,
    },
    /// Writing the receipt and system entries.
    Finishing,
}

/// Install settings.
#[derive(Clone, Debug)]
pub struct InstallOptions {
    /// Install directory.
    pub dir: PathBuf,
    /// Components to install (`base` is always added).
    pub components: Vec<String>,
    /// Target triple.
    pub target: String,
    /// System integration.
    pub integration: Integration,
    /// Copy the running installer into the install directory as the
    /// maintenance tool.
    pub copy_self: bool,
}

/// Result of an install.
#[derive(Debug)]
pub struct Summary {
    /// The receipt written.
    pub receipt: Receipt,
    /// Files fetched.
    pub fetched: usize,
    /// Files already correct.
    pub unchanged: usize,
    /// Files removed.
    pub removed: usize,
    /// Non fatal problems (integration entries).
    pub warnings: Vec<String>,
}

fn io(p: &Path, e: std::io::Error) -> String {
    format!("{}: {e}", p.display())
}

/// Files of the selection, in manifest order.
pub fn selection<'a>(m: &'a Manifest, target: &str, components: &[String]) -> Vec<&'a FileEntry> {
    m.files_for(target)
        .into_iter()
        .filter(|f| f.component == "base" || components.contains(&f.component))
        .collect()
}

/// Installs (or repairs, or updates) the selection into `opts.dir`.
///
/// # Errors
/// I/O, download or verification failures, cancellation, or a file in the
/// way that this installer did not create.
pub fn install(
    m: &Manifest,
    source: &dyn Source,
    opts: &InstallOptions,
    cancel: &AtomicBool,
    report: &mut dyn FnMut(Progress),
) -> Result<Summary, String> {
    let dir = &opts.dir;
    let old = Receipt::load(dir);
    let mut created_root = false;
    if !dir.exists() {
        std::fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
        created_root = true;
    }
    let files = selection(m, &opts.target, &opts.components);
    if files.is_empty() {
        return Err(format!("the release has no files for {}", opts.target));
    }
    let mut receipt = Receipt {
        product: "valkyr".into(),
        version: m.version.clone(),
        target: opts.target.clone(),
        components: opts.components.clone(),
        dirs: old.as_ref().map(|r| r.dirs.clone()).unwrap_or_default(),
        ..Receipt::default()
    };
    let _ = created_root;
    report(Progress::Start {
        files: files.len(),
        bytes: files.iter().map(|f| f.size).sum(),
    });
    let mut summary_fetched = 0;
    let mut summary_unchanged = 0;
    for (index, entry) in files.iter().enumerate() {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        report(Progress::File {
            index,
            path: entry.path.clone(),
            size: entry.size,
        });
        let dest = dir.join(&entry.path);
        // Directories, recorded when this installer creates them.
        let mut rel = String::new();
        let parts: Vec<&str> = entry.path.split('/').collect();
        for seg in &parts[..parts.len() - 1] {
            if !rel.is_empty() {
                rel.push('/');
            }
            rel.push_str(seg);
            let p = dir.join(&rel);
            if !p.is_dir() {
                std::fs::create_dir(&p).map_err(|e| io(&p, e))?;
                receipt.add_dir(&rel);
            }
        }
        if dest.exists() {
            if verify_file(&dest, entry).is_ok() {
                report(Progress::Bytes(entry.size));
                receipt.add_file(ReceiptFile {
                    path: entry.path.clone(),
                    sha256: entry.sha256.clone(),
                    size: entry.size,
                });
                summary_unchanged += 1;
                report(Progress::FileDone {
                    index,
                    path: entry.path.clone(),
                    outcome: Outcome::Unchanged,
                });
                continue;
            }
            let ours = old.as_ref().is_some_and(|r| r.file(&entry.path).is_some());
            if !ours {
                return Err(format!(
                    "{} already exists and was not installed by this setup; choose another folder",
                    dest.display()
                ));
            }
        }
        fetch_one(source, &m.version, entry, &dest, cancel, report)?;
        receipt.add_file(ReceiptFile {
            path: entry.path.clone(),
            sha256: entry.sha256.clone(),
            size: entry.size,
        });
        summary_fetched += 1;
        report(Progress::FileDone {
            index,
            path: entry.path.clone(),
            outcome: Outcome::Fetched,
        });
    }
    // Files of the previous install that are no longer selected.
    let mut removed = 0;
    if let Some(old) = &old {
        for f in &old.files {
            if f.path == platform::SETUP_NAME || receipt.file(&f.path).is_some() {
                continue;
            }
            if crate::manifest::safe_relative_path(&f.path)
                && std::fs::remove_file(dir.join(&f.path)).is_ok()
            {
                removed += 1;
                report(Progress::FileDone {
                    index: usize::MAX,
                    path: f.path.clone(),
                    outcome: Outcome::Removed,
                });
            }
        }
    }
    report(Progress::Finishing);
    let mut warnings = Vec::new();
    if opts.copy_self {
        match copy_self(dir) {
            Ok(true) => receipt
                .record_existing(dir, platform::SETUP_NAME)
                .map_err(|e| e.to_string())?,
            Ok(false) => {
                if dir.join(platform::SETUP_NAME).is_file() {
                    receipt
                        .record_existing(dir, platform::SETUP_NAME)
                        .map_err(|e| e.to_string())?;
                }
            }
            Err(e) => warnings.push(e),
        }
    }
    let bins: Vec<String> = files
        .iter()
        .filter(|f| f.exec && f.path.starts_with("bin/"))
        .map(|f| f.path.clone())
        .collect();
    let size = files.iter().map(|f| f.size).sum();
    // Drop old system entries that are not wanted any more.
    let (extras, mut w) = platform::integrate(dir, &m.version, size, &bins, opts.integration);
    warnings.append(&mut w);
    if let Some(old) = &old {
        for e in &old.extras {
            if !extras.contains(e) {
                if let Err(err) = platform::remove_extra(e) {
                    warnings.push(err);
                }
            }
        }
    }
    receipt.extras = extras;
    receipt.save(dir).map_err(|e| io(dir, e))?;
    Ok(Summary {
        receipt,
        fetched: summary_fetched,
        unchanged: summary_unchanged,
        removed,
        warnings,
    })
}

struct HashingWriter<'a> {
    file: &'a mut std::fs::File,
    hash: Sha256,
    n: u64,
}

impl Write for HashingWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.file.write(buf)?;
        self.hash.update(&buf[..n]);
        self.n += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

fn fetch_one(
    source: &dyn Source,
    version: &str,
    entry: &FileEntry,
    dest: &Path,
    cancel: &AtomicBool,
    report: &mut dyn FnMut(Progress),
) -> Result<(), String> {
    let part = dest.with_file_name(format!(
        "{}.part",
        dest.file_name().unwrap_or_default().to_string_lossy()
    ));
    let mut file = std::fs::File::create(&part).map_err(|e| io(&part, e))?;
    let mut w = HashingWriter {
        file: &mut file,
        hash: Sha256::new(),
        n: 0,
    };
    let r = source.fetch(
        version,
        entry,
        &mut w,
        &mut |n| report(Progress::Bytes(n)),
        cancel,
    );
    let (n, digest) = (w.n, crate::hex::encode(&w.hash.finalize()));
    let check = r.and_then(|()| {
        file.sync_all().map_err(|e| io(&part, e))?;
        if n != entry.size {
            return Err(format!(
                "{}: expected {} bytes, received {n}",
                entry.path, entry.size
            ));
        }
        if !digest.eq_ignore_ascii_case(&entry.sha256) {
            return Err(format!(
                "{}: SHA-256 does not match the signed manifest",
                entry.path
            ));
        }
        Ok(())
    });
    drop(file);
    if let Err(e) = check {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    #[cfg(unix)]
    if entry.exec {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755));
    }
    if dest.exists() {
        // Windows cannot rename over a file; a locked file (a running
        // server) fails here with a clear message.
        std::fs::remove_file(dest).map_err(|e| io(dest, e))?;
    }
    std::fs::rename(&part, dest).map_err(|e| io(dest, e))
}

/// Copies the running installer into the install directory. Returns
/// false when it already runs from there.
fn copy_self(dir: &Path) -> Result<bool, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dest = dir.join(platform::SETUP_NAME);
    if same_file(&exe, &dest) {
        return Ok(false);
    }
    std::fs::copy(&exe, &dest).map_err(|e| io(&dest, e))?;
    Ok(true)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Uninstalls using the receipt in `dir`. When the running executable is
/// the installed maintenance copy, it is removed after exit.
///
/// # Errors
/// No receipt in `dir`.
pub fn uninstall(dir: &Path) -> Result<UninstallReport, String> {
    let r = Receipt::load(dir).ok_or_else(|| {
        format!(
            "{} has no {}; nothing to uninstall",
            dir.display(),
            receipt::RECEIPT_NAME
        )
    })?;
    let exe = std::env::current_exe().ok();
    let self_installed = exe
        .as_deref()
        .is_some_and(|e| same_file(e, &dir.join(platform::SETUP_NAME)));
    let skip: &[&str] = if self_installed && cfg!(windows) {
        &[platform::SETUP_NAME]
    } else {
        &[]
    };
    let rep = receipt::uninstall(dir, &r, skip, platform::remove_extra);
    if self_installed && cfg!(windows) {
        if let Some(e) = exe {
            platform::delete_self_later(&e, dir);
        }
    }
    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{sha256_file, ANY_TARGET};
    use crate::source::DirSource;
    use crate::testutil::TempDir;

    fn entry(payload: &Path, path: &str, body: &[u8], component: &str) -> FileEntry {
        let mut e = FileEntry {
            path: path.into(),
            size: 0,
            sha256: String::new(),
            target: ANY_TARGET.into(),
            component: component.into(),
            asset: None,
            exec: false,
        };
        let p = payload.join(e.asset_name());
        std::fs::write(&p, body).unwrap();
        let (size, sha) = sha256_file(&p).unwrap();
        e.size = size;
        e.sha256 = sha;
        e
    }

    fn opts(dir: &Path, comps: &[&str]) -> InstallOptions {
        InstallOptions {
            dir: dir.to_path_buf(),
            components: comps.iter().map(|s| s.to_string()).collect(),
            target: "x86_64-unknown-linux-gnu".into(),
            integration: Integration {
                path: false,
                shortcut: false,
                uninstall_entry: false,
            },
            copy_self: false,
        }
    }

    #[test]
    fn install_repair_update_uninstall() {
        let tmp = TempDir::new("engine");
        let payload = tmp.path().join("payload");
        std::fs::create_dir_all(&payload).unwrap();
        let dir = tmp.path().join("app");
        let m = Manifest {
            version: "1.0.0".into(),
            files: vec![
                entry(&payload, "LICENSE-MIT", b"mit", "base"),
                entry(&payload, "bin/valkyr", b"cli v1", "cli"),
                entry(&payload, "bin/valkyr-server", b"server v1", "server"),
                entry(&payload, "include/valkyr.h", b"header", "sdk"),
            ],
        };
        let src = DirSource(payload.clone());
        let no = AtomicBool::new(false);
        let mut events = Vec::new();
        let s = install(&m, &src, &opts(&dir, &["cli", "server"]), &no, &mut |p| {
            events.push(p)
        })
        .unwrap();
        assert_eq!((s.fetched, s.unchanged), (3, 0));
        assert!(!dir.join("include").exists());
        assert!(events.contains(&Progress::Start {
            files: 3,
            bytes: 18
        }));

        // Repair: corrupt one file, only that one is fetched again.
        std::fs::write(dir.join("bin/valkyr"), b"evil").unwrap();
        let s = install(&m, &src, &opts(&dir, &["cli", "server"]), &no, &mut |_| {}).unwrap();
        assert_eq!((s.fetched, s.unchanged), (1, 2));
        assert_eq!(std::fs::read(dir.join("bin/valkyr")).unwrap(), b"cli v1");

        // A tampered payload never lands in place.
        std::fs::write(dir.join("bin/valkyr"), b"evil").unwrap();
        std::fs::write(payload.join(m.files[1].asset_name()), b"cli v2").unwrap();
        let err = install(&m, &src, &opts(&dir, &["cli", "server"]), &no, &mut |_| {}).unwrap_err();
        assert!(err.contains("SHA-256"), "{err}");
        assert!(!dir.join("bin/valkyr.part").exists());

        // Update: new manifest, server dropped from the selection.
        let m2 = Manifest {
            version: "1.1.0".into(),
            files: vec![
                m.files[0].clone(),
                entry(&payload, "bin/valkyr", b"cli v2", "cli"),
                m.files[2].clone(),
                m.files[3].clone(),
            ],
        };
        let s = install(&m2, &src, &opts(&dir, &["cli", "sdk"]), &no, &mut |_| {}).unwrap();
        assert_eq!((s.fetched, s.unchanged, s.removed), (2, 1, 1));
        assert!(!dir.join("bin/valkyr-server").exists());
        assert_eq!(Receipt::load(&dir).unwrap().version, "1.1.0");

        // A foreign file in the way stops the install.
        let other = tmp.path().join("other");
        std::fs::create_dir_all(other.join("bin")).unwrap();
        std::fs::write(other.join("bin/valkyr"), b"someone else's").unwrap();
        assert!(install(&m2, &src, &opts(&other, &["cli"]), &no, &mut |_| {}).is_err());
        assert_eq!(
            std::fs::read(other.join("bin/valkyr")).unwrap(),
            b"someone else's"
        );

        // Uninstall leaves user files.
        std::fs::write(dir.join("bin/my-script"), b"mine").unwrap();
        let rep = uninstall(&dir).unwrap();
        assert_eq!(rep.removed, 3);
        assert!(dir.join("bin/my-script").exists());
        assert!(!dir.join("LICENSE-MIT").exists());
        assert!(!dir.join("include").exists());
    }
}
