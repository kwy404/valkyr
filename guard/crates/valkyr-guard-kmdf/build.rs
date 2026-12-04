//! Build script of the kernel sensor.
//!
//! 1. Reads the studio identity (`VALKYR_DRIVER_IDENTITY`, default: the
//!    example identity) and the report seed (`VALKYR_REPORT_SEED`, hex;
//!    the public development seed is used only when the identity pins the
//!    development key) and writes `identity.rs` with the device names, the
//!    altitude and the signing key.
//! 2. Renders the version resource and compiles it with `rc.exe` when the
//!    tool is available (always inside a WDK environment).
//! 3. Lets `wdk-build` configure bindings and the kernel linker flags
//!    (including `/INTEGRITYCHECK`, required by the process callbacks).

use std::path::PathBuf;
use std::process::Command;
use valkyr_driver_identity::{dev_seed, hex32, render, Identity, RC_TEMPLATE};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let out = PathBuf::from(std::env::var("OUT_DIR")?);
    println!("cargo:rerun-if-env-changed=VALKYR_DRIVER_IDENTITY");
    println!("cargo:rerun-if-env-changed=VALKYR_REPORT_SEED");
    println!("cargo:rerun-if-env-changed=VALKYR_RC");

    let identity_path = std::env::var("VALKYR_DRIVER_IDENTITY")
        .map(PathBuf::from)
        .unwrap_or_else(|_| manifest.join("../valkyr-driver-identity/identity.example.toml"));
    println!("cargo:rerun-if-changed={}", identity_path.display());
    let identity =
        Identity::from_toml(&std::fs::read_to_string(&identity_path)?).map_err(|e| e.0)?;

    let seed = match std::env::var("VALKYR_REPORT_SEED") {
        Ok(s) if !s.trim().is_empty() => hex32("VALKYR_REPORT_SEED", s.trim()).map_err(|e| e.0)?,
        _ if identity.uses_dev_key() => dev_seed(),
        _ => return Err("VALKYR_REPORT_SEED must be set for an identity with a studio key".into()),
    };
    std::fs::write(
        out.join("identity.rs"),
        identity.rust_consts(&seed).map_err(|e| e.0)?,
    )?;

    // Version resource.
    let rc = render(RC_TEMPLATE, &identity.vars("01/01/2000")).map_err(|e| e.0)?;
    let rc_path = out.join("version.rc");
    std::fs::write(&rc_path, rc)?;
    let rc_exe = std::env::var("VALKYR_RC").unwrap_or_else(|_| "rc.exe".into());
    let res = out.join("version.res");
    match Command::new(&rc_exe).arg("/nologo").arg("/fo").arg(&res).arg(&rc_path).status() {
        Ok(s) if s.success() => println!("cargo:rustc-cdylib-link-arg={}", res.display()),
        _ => println!("cargo:warning=rc.exe not found or failed: the driver is built without a version resource"),
    }

    wdk_build::configure_wdk_binary_build()?;
    Ok(())
}
