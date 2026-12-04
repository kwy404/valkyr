//! Companion app settings, stored per user (the agent keeps its own).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Settings of the companion app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TraySettings {
    /// Language code, `None` follows the system.
    pub language: Option<String>,
    /// `system`, `dark` or `light`.
    pub theme: String,
    /// Start at login.
    pub autostart: bool,
}

impl Default for TraySettings {
    fn default() -> Self {
        TraySettings {
            language: None,
            theme: "system".into(),
            autostart: true,
        }
    }
}

/// Per user directory of the companion app.
pub fn dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Valkyr")
}

impl TraySettings {
    /// Loads the settings file, or the defaults.
    pub fn load() -> TraySettings {
        std::fs::read(dir().join("tray.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .map(TraySettings::sanitized)
            .unwrap_or_default()
    }

    fn sanitized(mut self) -> TraySettings {
        if !matches!(self.theme.as_str(), "system" | "dark" | "light") {
            self.theme = "system".into();
        }
        if let Some(l) = &self.language {
            self.language = crate::i18n::normalize(l).map(str::to_string);
        }
        self
    }

    /// Saves the settings file.
    pub fn save(&self) -> std::io::Result<()> {
        let d = dir();
        std::fs::create_dir_all(&d)?;
        std::fs::write(
            d.join("tray.json"),
            serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?,
        )
    }

    /// Effective language code.
    pub fn language(&self) -> &'static str {
        self.language
            .as_deref()
            .and_then(crate::i18n::normalize)
            .unwrap_or_else(crate::i18n::system_language)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_unknown_values() {
        let s = TraySettings {
            language: Some("pt-BR".into()),
            theme: "neon".into(),
            autostart: false,
        }
        .sanitized();
        assert_eq!(s.theme, "system");
        assert_eq!(s.language.as_deref(), Some("pt"));
        assert_eq!(s.language(), "pt");
        let d = TraySettings {
            language: Some("xx".into()),
            ..Default::default()
        }
        .sanitized();
        assert_eq!(d.language, None);
    }
}
