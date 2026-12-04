//! Start at login, per user, without elevation.
//!
//! * Windows: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
//! * macOS: `~/Library/LaunchAgents/io.github.kwy404.valkyr.tray.plist`.
//! * Linux: `~/.config/autostart/valkyr-tray.desktop` (XDG autostart).

use std::path::PathBuf;

#[cfg_attr(not(windows), allow(dead_code))]
const NAME: &str = "ValkyrTray";

fn exe() -> std::io::Result<PathBuf> {
    std::env::current_exe()
}

/// Enables or disables start at login.
pub fn set(enabled: bool) -> std::io::Result<()> {
    imp::set(enabled)
}

/// `true` when start at login is registered.
pub fn is_enabled() -> bool {
    imp::is_enabled()
}

#[cfg(windows)]
mod imp {
    use super::*;
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    pub fn set(enabled: bool) -> std::io::Result<()> {
        let key = windows_registry::CURRENT_USER
            .create(KEY)
            .map_err(std::io::Error::other)?;
        if enabled {
            let cmd = format!("\"{}\" --background", exe()?.display());
            key.set_string(NAME, &cmd).map_err(std::io::Error::other)
        } else {
            match key.remove_value(NAME) {
                Ok(()) => Ok(()),
                Err(_) if !is_enabled() => Ok(()),
                Err(e) => Err(std::io::Error::other(e)),
            }
        }
    }

    pub fn is_enabled() -> bool {
        windows_registry::CURRENT_USER
            .open(KEY)
            .and_then(|k| k.get_string(NAME))
            .is_ok()
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;

    fn plist() -> PathBuf {
        dirs::home_dir()
            .unwrap_or_default()
            .join("Library/LaunchAgents/io.github.kwy404.valkyr.tray.plist")
    }

    pub fn set(enabled: bool) -> std::io::Result<()> {
        let p = plist();
        if !enabled {
            return match std::fs::remove_file(&p) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>io.github.kwy404.valkyr.tray</string>\n<key>ProgramArguments</key><array><string>{}</string><string>--background</string></array>\n<key>RunAtLoad</key><true/>\n<key>ProcessType</key><string>Interactive</string>\n</dict></plist>\n",
            xml_escape(&exe()?.display().to_string())
        );
        std::fs::create_dir_all(p.parent().unwrap_or(&p))?;
        std::fs::write(p, body)
    }

    pub fn is_enabled() -> bool {
        plist().exists()
    }

    fn xml_escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    use super::*;

    fn desktop() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_default()
            .join("autostart/valkyr-tray.desktop")
    }

    pub fn set(enabled: bool) -> std::io::Result<()> {
        let p = desktop();
        if !enabled {
            return match std::fs::remove_file(&p) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        let exe = exe()?.display().to_string().replace('"', "\\\"");
        let body = format!(
            "[Desktop Entry]\nType=Application\nName=Valkyr\nComment=Fair play companion\nExec=\"{exe}\" --background\nX-GNOME-Autostart-enabled=true\nX-KDE-autostart-after=panel\nNoDisplay=false\n"
        );
        std::fs::create_dir_all(p.parent().unwrap_or(&p))?;
        std::fs::write(p, body)?;
        Ok(())
    }

    pub fn is_enabled() -> bool {
        desktop().exists()
    }
}
