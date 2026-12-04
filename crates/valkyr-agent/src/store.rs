//! Small JSON files in the agent data directory.

use serde::de::DeserializeOwned;
use serde::Serialize;
use std::path::Path;

/// Reads a JSON file, or the default when it is missing or unreadable
/// (a corrupt file is renamed to `<name>.bad` so it can be inspected).
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    match std::fs::read(path) {
        Ok(b) => match serde_json::from_slice(&b) {
            Ok(v) => v,
            Err(_) => {
                let _ = std::fs::rename(path, path.with_extension("bad"));
                T::default()
            }
        },
        Err(_) => T::default(),
    }
}

/// Writes a JSON file atomically (temporary file, then rename).
pub fn save<T: Serialize>(path: &Path, v: &T) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(
        &tmp,
        serde_json::to_vec_pretty(v).map_err(std::io::Error::other)?,
    )?;
    std::fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_corrupt_file() {
        let dir = std::env::temp_dir().join(format!("valkyr-store-{}", std::process::id()));
        let p = dir.join("x.json");
        assert_eq!(load::<Vec<u32>>(&p), Vec::<u32>::new());
        save(&p, &vec![1u32, 2]).unwrap();
        assert_eq!(load::<Vec<u32>>(&p), vec![1, 2]);
        std::fs::write(&p, "{").unwrap();
        assert_eq!(load::<Vec<u32>>(&p), Vec::<u32>::new());
        assert!(p.with_extension("bad").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
