//! `agent.toml`: where the sensor package lives and which key to pin.
//!
//! ```toml
//! # Directory with the studio's signed sensor package (INF, SYS, CAT on
//! # Windows; the eBPF object on Linux).
//! sensor_dir = "C:/Program Files/Example Game/valkyr-sensor"
//! # Identity file the sensor was built with (pins the report key).
//! identity = "C:/Program Files/Example Game/valkyr-sensor/identity.toml"
//! # Optional update manifest written by the game launcher.
//! update_manifest = "C:/ProgramData/Example Game/valkyr-update.json"
//! ```

use serde::Deserialize;
use std::path::{Path, PathBuf};
use valkyr_driver_identity::Identity;

/// Agent configuration.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentConfig {
    /// Sensor package directory.
    pub sensor_dir: Option<PathBuf>,
    /// Sensor identity file.
    pub identity: Option<PathBuf>,
    /// Update manifest (`{"version": "...", "notes_url": "..."}`).
    pub update_manifest: Option<PathBuf>,
}

impl AgentConfig {
    /// Reads `agent.toml` from `dir`; a missing file gives the defaults.
    pub fn load(dir: &Path) -> Result<AgentConfig, String> {
        let p = dir.join("agent.toml");
        match std::fs::read_to_string(&p) {
            Ok(s) => toml::from_str(&s).map_err(|e| format!("{}: {e}", p.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(AgentConfig::default()),
            Err(e) => Err(format!("{}: {e}", p.display())),
        }
    }

    /// Loads the sensor identity, if configured.
    pub fn identity(&self) -> Result<Option<Identity>, String> {
        let Some(p) = &self.identity else {
            return Ok(None);
        };
        let s = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
        Identity::from_toml(&s).map(Some).map_err(|e| e.to_string())
    }
}
