//! Command line helper used by the driver packaging scripts and the
//! signing workflow.
//!
//! ```text
//! valkyr-driver-identity render  <identity.toml> <out_dir> [MM/DD/YYYY]
//! valkyr-driver-identity check   <identity.toml> [--release]
//! valkyr-driver-identity pubkey
//! ```
//!
//! `render` writes `<service_name>.inf`, `version.rc` and `service_name.txt`.
//! `check` verifies that `VALKYR_REPORT_SEED` (hex) matches the pinned key;
//! with `--release` it also refuses the public development key.
//! `pubkey` prints the public key of `VALKYR_REPORT_SEED`.

use std::process::ExitCode;
use valkyr_driver_identity::{
    dev_seed, hex32, public_key_of, render, to_hex, Identity, INF_TEMPLATE, RC_TEMPLATE,
};

fn seed_from_env(identity: Option<&Identity>) -> Result<[u8; 32], String> {
    match std::env::var("VALKYR_REPORT_SEED") {
        Ok(s) if !s.trim().is_empty() => hex32("VALKYR_REPORT_SEED", s.trim()).map_err(|e| e.0),
        _ => match identity {
            Some(id) if id.uses_dev_key() => Ok(dev_seed()),
            _ => Err("VALKYR_REPORT_SEED is not set".into()),
        },
    }
}

fn load(path: &str) -> Result<Identity, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    Identity::from_toml(&text).map_err(|e| e.0)
}

fn today_mdy() -> String {
    // Civil date from the Unix clock (UTC), no extra dependency.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let z = secs / 86_400 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{m:02}/{d:02}/{y:04}")
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("render") if args.len() >= 3 => {
            let id = load(&args[1])?;
            let out = std::path::Path::new(&args[2]);
            std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
            let date = args.get(3).cloned().unwrap_or_else(today_mdy);
            let vars = id.vars(&date);
            let inf = render(INF_TEMPLATE, &vars).map_err(|e| e.0)?;
            let rc = render(RC_TEMPLATE, &vars).map_err(|e| e.0)?;
            let name = vars.iter().find(|(k, _)| *k == "service_name").map(|(_, v)| v.clone()).unwrap_or_default();
            // INF files are read by setupapi; CRLF line endings are the norm.
            std::fs::write(out.join(format!("{name}.inf")), inf.replace('\n', "\r\n")).map_err(|e| e.to_string())?;
            std::fs::write(out.join("version.rc"), rc.replace('\n', "\r\n")).map_err(|e| e.to_string())?;
            std::fs::write(out.join("service_name.txt"), &name).map_err(|e| e.to_string())?;
            println!("{name}");
            Ok(())
        }
        Some("check") if args.len() >= 2 => {
            let id = load(&args[1])?;
            let release = args.iter().any(|a| a == "--release");
            if release && id.uses_dev_key() {
                return Err("the identity pins the public development key; release builds need the studio key".into());
            }
            let seed = seed_from_env(if release { None } else { Some(&id) })?;
            id.check_seed(&seed).map_err(|e| e.0)?;
            println!("ok {}", id.version_string());
            Ok(())
        }
        Some("pubkey") => {
            let seed = seed_from_env(None)?;
            println!("{}", to_hex(&public_key_of(&seed)));
            Ok(())
        }
        _ => Err("usage: valkyr-driver-identity render <identity.toml> <out_dir> [MM/DD/YYYY] | check <identity.toml> [--release] | pubkey".into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
