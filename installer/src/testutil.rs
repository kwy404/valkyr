//! Temporary directories for tests.

use std::path::{Path, PathBuf};

/// A directory removed on drop.
pub struct TempDir(PathBuf);

impl TempDir {
    /// Creates a fresh directory below the system temp dir.
    pub fn new(name: &str) -> TempDir {
        let mut n = [0u8; 8];
        getrandom::getrandom(&mut n).unwrap();
        let p = std::env::temp_dir().join(format!(
            "valkyr-installer-test-{name}-{}",
            crate::hex::encode(&n)
        ));
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }

    /// The path.
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
