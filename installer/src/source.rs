//! Where release files come from: GitHub Releases over HTTPS, or a local
//! payload directory holding `manifest.json`, `manifest.json.sig` and the
//! `payload-*` assets (an adjacent folder or `--payload DIR`).

use crate::manifest::FileEntry;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// GitHub repository the installer reads releases from.
pub const REPO: &str = "kwy404/valkyr";
/// Largest accepted manifest (bytes).
pub const MAX_MANIFEST: u64 = 4 * 1024 * 1024;

/// Manifest bytes and the optional detached signature.
pub type ManifestBytes = (Vec<u8>, Option<Vec<u8>>);

/// A place to read the manifest and file contents from.
pub trait Source: Send + Sync {
    /// Reads `manifest.json` and `manifest.json.sig` (if present) of the
    /// latest release, or of a given version (used by repair).
    ///
    /// # Errors
    /// Network or I/O errors.
    fn manifest(&self, version: Option<&str>) -> Result<ManifestBytes, String>;

    /// Streams one file's content into `out`, reporting bytes as they
    /// arrive. Must stop when `cancel` becomes true.
    ///
    /// # Errors
    /// Network or I/O errors, cancellation, oversized content.
    fn fetch(
        &self,
        version: &str,
        entry: &FileEntry,
        out: &mut dyn Write,
        progress: &mut dyn FnMut(u64),
        cancel: &AtomicBool,
    ) -> Result<(), String>;

    /// Short description for messages.
    fn describe(&self) -> String;
}

/// Copies at most `limit` bytes plus one (to detect oversized content).
fn pump(
    mut r: impl Read,
    out: &mut dyn Write,
    limit: u64,
    progress: &mut dyn FnMut(u64),
    cancel: &AtomicBool,
) -> Result<(), String> {
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        let n = r.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(());
        }
        total += n as u64;
        if total > limit {
            return Err("content is larger than the manifest says".into());
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        progress(n as u64);
    }
}

/// A local payload directory.
pub struct DirSource(pub PathBuf);

impl Source for DirSource {
    fn manifest(&self, _version: Option<&str>) -> Result<ManifestBytes, String> {
        let m = std::fs::read(self.0.join("manifest.json"))
            .map_err(|e| format!("{}: {e}", self.0.join("manifest.json").display()))?;
        let sig = std::fs::read(self.0.join("manifest.json.sig")).ok();
        Ok((m, sig))
    }

    fn fetch(
        &self,
        _version: &str,
        entry: &FileEntry,
        out: &mut dyn Write,
        progress: &mut dyn FnMut(u64),
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        let p = self.0.join(entry.asset_name());
        let f = std::fs::File::open(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        pump(f, out, entry.size, progress, cancel)
    }

    fn describe(&self) -> String {
        self.0.display().to_string()
    }
}

/// Finds a payload folder next to the running executable.
pub fn adjacent_payload() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.join("payload");
    dir.join("manifest.json").is_file().then_some(dir)
}

/// GitHub Releases over HTTPS.
#[cfg(feature = "net")]
pub struct GithubSource {
    agent: ureq::Agent,
}

#[cfg(feature = "net")]
impl Default for GithubSource {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "net")]
impl GithubSource {
    /// Creates the client (HTTPS only, redirects followed).
    pub fn new() -> GithubSource {
        GithubSource {
            agent: ureq::AgentBuilder::new()
                .https_only(true)
                .timeout_connect(std::time::Duration::from_secs(15))
                .timeout_read(std::time::Duration::from_secs(60))
                .user_agent(concat!("valkyr-installer/", env!("CARGO_PKG_VERSION")))
                .build(),
        }
    }

    fn get(&self, url: &str) -> Result<ureq::Response, String> {
        self.agent.get(url).call().map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("{url}: HTTP {code}"),
            other => format!("{url}: {other}"),
        })
    }

    fn get_small(&self, url: &str) -> Result<Vec<u8>, String> {
        let mut v = Vec::new();
        self.get(url)?
            .into_reader()
            .take(MAX_MANIFEST)
            .read_to_end(&mut v)
            .map_err(|e| e.to_string())?;
        Ok(v)
    }

    /// Latest published release version (tag without `v`).
    ///
    /// # Errors
    /// Network errors or an unexpected response.
    pub fn latest_version(&self) -> Result<String, String> {
        let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
        let resp = self
            .agent
            .get(&url)
            .set("Accept", "application/vnd.github+json")
            .call()
            .map_err(|e| format!("{url}: {e}"))?;
        let mut v = Vec::new();
        resp.into_reader()
            .take(MAX_MANIFEST)
            .read_to_end(&mut v)
            .map_err(|e| e.to_string())?;
        let j: serde_json::Value = serde_json::from_slice(&v).map_err(|e| e.to_string())?;
        let tag = j["tag_name"].as_str().ok_or("no tag_name in response")?;
        Ok(tag.trim_start_matches('v').to_string())
    }
}

#[cfg(feature = "net")]
impl Source for GithubSource {
    fn manifest(&self, version: Option<&str>) -> Result<ManifestBytes, String> {
        let base = match version {
            Some(v) => format!("https://github.com/{REPO}/releases/download/v{v}"),
            None => format!("https://github.com/{REPO}/releases/latest/download"),
        };
        let m = self.get_small(&format!("{base}/manifest.json"))?;
        let sig = self.get_small(&format!("{base}/manifest.json.sig")).ok();
        Ok((m, sig))
    }

    fn fetch(
        &self,
        version: &str,
        entry: &FileEntry,
        out: &mut dyn Write,
        progress: &mut dyn FnMut(u64),
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        // Pin the files to the manifest's release, not to "latest", so a
        // release published mid install cannot mix versions.
        let url = format!(
            "https://github.com/{REPO}/releases/download/v{version}/{}",
            entry.asset_name()
        );
        let r = self.get(&url)?.into_reader();
        pump(r, out, entry.size, progress, cancel)
    }

    fn describe(&self) -> String {
        format!("github.com/{REPO}")
    }
}

/// Compares dotted versions numerically (`0.10.0` > `0.9.2`); a pre
/// release suffix sorts before the plain version.
pub fn version_newer(candidate: &str, installed: &str) -> bool {
    fn parts(v: &str) -> (Vec<u64>, bool) {
        let v = v.trim_start_matches('v');
        let (core, pre) = match v.split_once('-') {
            Some((c, _)) => (c, true),
            None => (v, false),
        };
        (
            core.split('.').map(|p| p.parse().unwrap_or(0)).collect(),
            pre,
        )
    }
    let (a, ap) = parts(candidate);
    let (b, bp) = parts(installed);
    match a.cmp(&b) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => bp && !ap,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn versions_compare() {
        use super::version_newer as n;
        assert!(n("0.10.0", "0.9.2"));
        assert!(n("v1.0.0", "1.0.0-rc.1"));
        assert!(!n("1.0.0", "1.0.0"));
        assert!(!n("0.9.0", "0.10.0"));
    }
}
