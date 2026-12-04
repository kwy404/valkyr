//! Operating system conventions and integration: install locations, the
//! Windows Add/Remove Programs entry, Start menu shortcut and user PATH,
//! command links on Linux and macOS, the folder picker and opening folders.
//!
//! Everything here is per user. Nothing needs administrator rights.

use crate::receipt::Extra;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Rust target triple this installer was built for.
pub const fn current_target() -> &'static str {
    if cfg!(all(windows, target_arch = "x86_64")) {
        "x86_64-pc-windows-msvc"
    } else if cfg!(all(windows, target_arch = "aarch64")) {
        "aarch64-pc-windows-msvc"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "aarch64-apple-darwin"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "x86_64-apple-darwin"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "aarch64-unknown-linux-gnu"
    } else {
        "x86_64-unknown-linux-gnu"
    }
}

/// File name of the maintenance copy of the installer kept in the install
/// directory (used by the uninstall entry and the Start menu shortcut).
pub const SETUP_NAME: &str = if cfg!(windows) {
    "valkyr-setup.exe"
} else {
    "valkyr-setup"
};

/// Registry key (below HKCU) of the Add/Remove Programs entry.
pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\valkyr";

fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Default per user install directory.
pub fn default_install_dir() -> PathBuf {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join("AppData").join("Local"))
            .join("Programs")
            .join("valkyr")
    } else if cfg!(target_os = "macos") {
        home().join("Applications").join("Valkyr")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".local").join("share"))
            .join("valkyr")
    }
}

/// Per user directory for command links on Linux and macOS.
pub fn user_bin_dir() -> PathBuf {
    home().join(".local").join("bin")
}

/// Windows Start menu folder for the shortcut.
pub fn start_menu_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join("AppData").join("Roaming"))
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Valkyr")
}

/// The user's UI locale where the environment does not say it.
pub fn user_locale() -> Option<String> {
    #[cfg(windows)]
    {
        let k = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(r"Control Panel\International")
            .ok()?;
        k.get_value::<String, _>("LocaleName").ok()
    }
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("defaults")
            .args(["read", "-g", "AppleLocale"])
            .output()
            .ok()?;
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}

#[cfg(windows)]
fn powershell(script: &str, env: &[(&str, &str)]) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        script,
    ])
    .creation_flags(CREATE_NO_WINDOW);
    // Values travel in environment variables, never inside the script text.
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd.output().map_err(|e| format!("powershell: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// What the install should integrate with the system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Integration {
    /// Add `bin` to the user PATH (Windows) or link commands into
    /// `~/.local/bin` (Linux, macOS).
    pub path: bool,
    /// Start menu shortcut (Windows only).
    pub shortcut: bool,
    /// Add/Remove Programs entry (Windows only).
    pub uninstall_entry: bool,
}

/// Creates the requested integration entries. Returns what was created
/// (for the receipt) and warnings for entries that failed.
pub fn integrate(
    dir: &Path,
    version: &str,
    size_bytes: u64,
    bin_files: &[String],
    opts: Integration,
) -> (Vec<Extra>, Vec<String>) {
    let mut extras = Vec::new();
    let mut warnings = Vec::new();
    let setup = dir.join(SETUP_NAME);
    #[cfg(windows)]
    {
        let _ = bin_files;
        if opts.uninstall_entry {
            match register_uninstall(dir, &setup, version, size_bytes) {
                Ok(()) => extras.push(Extra::RegistryKey {
                    key: UNINSTALL_KEY.to_string(),
                }),
                Err(e) => warnings.push(format!("uninstall entry: {e}")),
            }
        }
        if opts.shortcut {
            let lnk = start_menu_dir().join("Valkyr Setup.lnk");
            match create_shortcut(&lnk, &setup, dir) {
                Ok(()) => extras.push(Extra::Shortcut { path: lnk }),
                Err(e) => warnings.push(format!("shortcut: {e}")),
            }
        }
        if opts.path {
            let bin = dir.join("bin");
            match add_user_path(&bin) {
                Ok(()) => extras.push(Extra::UserPath { dir: bin }),
                Err(e) => warnings.push(format!("PATH: {e}")),
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (
            version,
            size_bytes,
            &setup,
            opts.shortcut,
            opts.uninstall_entry,
        );
        if opts.path {
            let links = user_bin_dir();
            if let Err(e) = std::fs::create_dir_all(&links) {
                warnings.push(format!("{}: {e}", links.display()));
            }
            for rel in bin_files {
                let target = dir.join(rel);
                let Some(name) = target.file_name() else {
                    continue;
                };
                let link = links.join(name);
                if let Ok(existing) = std::fs::read_link(&link) {
                    if existing == target {
                        extras.push(Extra::Symlink { path: link, target });
                        continue;
                    }
                }
                if link.exists() || std::fs::symlink_metadata(&link).is_ok() {
                    warnings.push(format!("{} exists; not replaced", link.display()));
                    continue;
                }
                match std::os::unix::fs::symlink(&target, &link) {
                    Ok(()) => extras.push(Extra::Symlink { path: link, target }),
                    Err(e) => warnings.push(format!("{}: {e}", link.display())),
                }
            }
        }
    }
    (extras, warnings)
}

/// Removes one integration entry recorded in a receipt.
///
/// # Errors
/// The entry could not be removed.
pub fn remove_extra(extra: &Extra) -> Result<(), String> {
    match extra {
        Extra::Shortcut { path } => {
            match std::fs::remove_file(path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("{}: {e}", path.display())),
            }
            if let Some(parent) = path.parent() {
                let _ = std::fs::remove_dir(parent);
            }
            Ok(())
        }
        #[cfg(windows)]
        Extra::RegistryKey { key } => {
            let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
            match hkcu.delete_subkey_all(key) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(format!("registry {key}: {e}")),
            }
        }
        #[cfg(windows)]
        Extra::UserPath { dir } => remove_user_path(dir),
        #[cfg(not(windows))]
        Extra::RegistryKey { .. } | Extra::UserPath { .. } => Ok(()),
        Extra::Symlink { path, target } => match std::fs::read_link(path) {
            Ok(t) if &t == target => std::fs::remove_file(path).map_err(|e| e.to_string()),
            _ => Ok(()),
        },
    }
}

#[cfg(windows)]
fn register_uninstall(dir: &Path, setup: &Path, version: &str, size: u64) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    let hkcu = winreg::RegKey::predef(HKEY_CURRENT_USER);
    let (k, _) = hkcu
        .create_subkey(UNINSTALL_KEY)
        .map_err(|e| e.to_string())?;
    let setup_q = format!("\"{}\"", setup.display());
    let set = |name: &str, v: &str| k.set_value(name, &v.to_string()).map_err(|e| e.to_string());
    set("DisplayName", "valkyr")?;
    set("DisplayVersion", version)?;
    set("Publisher", "valkyr project")?;
    set("InstallLocation", &dir.display().to_string())?;
    set("DisplayIcon", &setup.display().to_string())?;
    set("UninstallString", &format!("{setup_q} --uninstall"))?;
    set(
        "QuietUninstallString",
        &format!("{setup_q} --uninstall --quiet"),
    )?;
    set("ModifyPath", &setup_q)?;
    set("URLInfoAbout", "https://github.com/kwy404/valkyr")?;
    set("HelpLink", "https://kwy404.github.io/valkyr/")?;
    let kb = u32::try_from(size / 1024).unwrap_or(u32::MAX);
    k.set_value("EstimatedSize", &kb)
        .map_err(|e| e.to_string())?;
    k.set_value("NoRepair", &0u32).map_err(|e| e.to_string())?;
    k.set_value("NoModify", &0u32).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(windows)]
fn create_shortcut(lnk: &Path, target: &Path, workdir: &Path) -> Result<(), String> {
    if let Some(p) = lnk.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    powershell(
        "$s = (New-Object -ComObject WScript.Shell).CreateShortcut($env:VK_LNK); \
         $s.TargetPath = $env:VK_TARGET; $s.WorkingDirectory = $env:VK_DIR; \
         $s.Description = 'Repair, update or uninstall valkyr'; $s.Save()",
        &[
            ("VK_LNK", &lnk.display().to_string()),
            ("VK_TARGET", &target.display().to_string()),
            ("VK_DIR", &workdir.display().to_string()),
        ],
    )
    .map(|_| ())
}

#[cfg(windows)]
fn add_user_path(dir: &Path) -> Result<(), String> {
    powershell(
        "$p = [Environment]::GetEnvironmentVariable('Path', 'User'); if ($null -eq $p) { $p = '' }; \
         $parts = @($p -split ';' | Where-Object { $_ -ne '' }); \
         if ($parts -notcontains $env:VK_DIR) { $parts += $env:VK_DIR; \
         [Environment]::SetEnvironmentVariable('Path', ($parts -join ';'), 'User') }",
        &[("VK_DIR", &dir.display().to_string())],
    )
    .map(|_| ())
}

#[cfg(windows)]
fn remove_user_path(dir: &Path) -> Result<(), String> {
    powershell(
        "$p = [Environment]::GetEnvironmentVariable('Path', 'User'); if ($null -eq $p) { exit 0 }; \
         $parts = @($p -split ';' | Where-Object { $_ -ne '' -and $_ -ne $env:VK_DIR }); \
         [Environment]::SetEnvironmentVariable('Path', ($parts -join ';'), 'User')",
        &[("VK_DIR", &dir.display().to_string())],
    )
    .map(|_| ())
}

/// Shows the system folder picker. Returns `None` when cancelled or when
/// no picker is available (the text field still works).
pub fn pick_folder(start: &Path, title: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    let out = powershell(
        "Add-Type -AssemblyName System.Windows.Forms; \
         $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
         $d.Description = $env:VK_TITLE; $d.SelectedPath = $env:VK_DIR; $d.ShowNewFolderButton = $true; \
         if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { $d.SelectedPath }",
        &[("VK_TITLE", title), ("VK_DIR", &start.display().to_string())],
    )
    .ok();
    #[cfg(target_os = "macos")]
    let out = {
        // The picker needs a folder that exists; the install folder usually
        // does not yet, so open the nearest existing parent instead.
        let from = start
            .ancestors()
            .find(|p| p.is_dir())
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "/".to_string());
        Command::new("osascript")
            .args([
                "-e",
                "on run argv",
                "-e",
                "POSIX path of (choose folder with prompt (item 1 of argv) default location (POSIX file (item 2 of argv)))",
                "-e",
                "end run",
                title,
                from.as_str(),
            ])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let out = {
        let start_s = format!("{}/", start.display());
        let tries: [(&str, Vec<&str>); 2] = [
            (
                "zenity",
                vec![
                    "--file-selection",
                    "--directory",
                    "--title",
                    title,
                    "--filename",
                    &start_s,
                ],
            ),
            (
                "kdialog",
                vec!["--getexistingdirectory", &start_s, "--title", title],
            ),
        ];
        tries.iter().find_map(|(cmd, args)| {
            Command::new(cmd)
                .args(args)
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        })
    };
    out.filter(|s| !s.is_empty()).map(PathBuf::from)
}

/// Opens a folder in the system file manager.
pub fn open_folder(dir: &Path) {
    let cmd = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = Command::new(cmd).arg(dir).spawn();
}

/// After an uninstall run from the installed copy: removes that copy and
/// the then empty install folder once this process has exited.
pub fn delete_self_later(exe: &Path, dir: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        let script = format!(
            "ping 127.0.0.1 -n 3 > nul & del /f /q \"{}\" & rmdir \"{}\"",
            exe.display(),
            dir.display()
        );
        let _ = Command::new("cmd.exe")
            .args(["/d", "/c", &script])
            .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        // Unix lets a running program delete its own file.
        let _ = std::fs::remove_file(exe);
        let _ = std::fs::remove_dir(dir);
    }
}

/// Human readable byte count.
pub fn human_bytes(n: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = n as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn bytes_are_readable() {
        assert_eq!(super::human_bytes(512), "512 B");
        assert_eq!(super::human_bytes(1536), "1.5 KB");
        assert_eq!(super::human_bytes(5 * 1024 * 1024), "5.0 MB");
        assert!(
            super::default_install_dir().ends_with("valkyr")
                || super::default_install_dir().ends_with("Valkyr")
        );
    }
}
