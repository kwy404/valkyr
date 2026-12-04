//! Sample data for screenshots and tests (never used to install).

use crate::manifest::{FileEntry, Manifest, ANY_TARGET};
use crate::platform::current_target;

/// A realistic manifest for the current target with placeholder hashes.
pub fn manifest() -> Manifest {
    let t = current_target();
    let win = t.contains("windows");
    let exe = if win { ".exe" } else { "" };
    let mut files: Vec<(String, u64, &str, &str, bool)> = vec![
        ("LICENSE-MIT".into(), 1_079, ANY_TARGET, "base", false),
        ("LICENSE-APACHE".into(), 10_847, ANY_TARGET, "base", false),
        ("README.md".into(), 6_210, ANY_TARGET, "base", false),
        (
            format!("bin/valkyr-server{exe}"),
            3_912_704,
            t,
            "server",
            true,
        ),
        (format!("bin/valkyr{exe}"), 2_746_368, t, "cli", true),
    ];
    let libs: &[(&str, u64)] = if win {
        &[
            ("lib/valkyr_ffi.dll", 1_204_224),
            ("lib/valkyr_ffi.dll.lib", 18_912),
            ("lib/valkyr_ffi.lib", 9_870_336),
        ]
    } else if t.contains("apple") {
        &[
            ("lib/libvalkyr_ffi.dylib", 1_102_336),
            ("lib/libvalkyr_ffi.a", 9_420_016),
        ]
    } else {
        &[
            ("lib/libvalkyr_ffi.so", 1_160_808),
            ("lib/libvalkyr_ffi.a", 9_512_202),
        ]
    };
    for (p, s) in libs {
        files.push((p.to_string(), *s, t, "sdk", false));
    }
    files.push(("include/valkyr.h".into(), 21_455, ANY_TARGET, "sdk", false));
    Manifest {
        version: "0.1.0".into(),
        files: files
            .into_iter()
            .map(|(path, size, target, component, exec)| FileEntry {
                path,
                size,
                sha256: "0".repeat(64),
                target: target.into(),
                component: component.into(),
                asset: None,
                exec,
            })
            .collect(),
    }
}
