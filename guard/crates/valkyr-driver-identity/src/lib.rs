//! Build identity of the valkyr kernel sensor.
//!
//! The valkyr project publishes the sensor as source and unsigned CI
//! artifacts only. Each game studio that ships tier 3 builds its own copy,
//! signs it with its own EV certificate and Microsoft attestation, and
//! gives it its own identity: service name, device name, display name,
//! version resource, `ObRegisterCallbacks` altitude and the public key the
//! agent pins for the report channel.
//!
//! This crate reads that identity from a small TOML file (see
//! `identity.example.toml`), validates every value, and renders the files
//! the driver build needs: generated Rust constants, the INF and the
//! version resource script. It is used by the driver `build.rs`, by the
//! agent (to pin the key) and by the release workflow (to refuse the
//! development key).

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use ed25519_dalek::SigningKey;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fmt;

/// Device security descriptor: only LocalSystem and Administrators can
/// open the sensor device. The agent runs as a system service.
pub const DEVICE_SDDL: &str = "D:P(A;;GA;;;SY)(A;;GA;;;BA)";

/// Text the development seed is derived from. The development key is
/// public on purpose: builds signed with it are test builds only, and the
/// release workflow refuses it.
pub const DEV_SEED_LABEL: &str = "valkyr-guard development report key, public, never ship";

/// Validated identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// Service key name.
    pub service_name: String,
    /// Device object name.
    pub device_name: String,
    /// Human readable name.
    pub display_name: String,
    /// Version resource company.
    pub company: String,
    /// Version resource product.
    pub product: String,
    /// Four part version.
    pub version: [u16; 4],
    /// `ObRegisterCallbacks` altitude.
    pub altitude: String,
    /// Pinned Ed25519 public key of the report channel.
    pub report_public_key: [u8; 32],
}

/// Identity error, naming the offending field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

fn err<T>(msg: impl Into<String>) -> Result<T, Error> {
    Err(Error(msg.into()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    driver: Raw,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    service_name: String,
    device_name: String,
    display_name: String,
    company: String,
    product: String,
    version: String,
    altitude: String,
    report_public_key: String,
}

fn ident(field: &str, v: &str) -> Result<(), Error> {
    let ok = (3..=32).contains(&v.len())
        && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && v.as_bytes()[0].is_ascii_alphabetic();
    if ok {
        Ok(())
    } else {
        err(format!(
            "{field}: use 3 to 32 letters, digits or underscore, starting with a letter"
        ))
    }
}

fn text(field: &str, v: &str) -> Result<(), Error> {
    let ok = !v.trim().is_empty()
        && v.len() <= 96
        && v.bytes()
            .all(|b| (0x20..0x7f).contains(&b) && !b"\"\\{}%;".contains(&b));
    if ok {
        Ok(())
    } else {
        err(format!("{field}: printable ASCII up to 96 characters without quotes, backslash, braces, percent or semicolon"))
    }
}

/// Parses a hex string of exactly 32 bytes.
pub fn hex32(field: &str, v: &str) -> Result<[u8; 32], Error> {
    let v = v.trim();
    if v.len() != 64 {
        return err(format!("{field}: expected 64 hex characters"));
    }
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&v[2 * i..2 * i + 2], 16)
            .or_else(|_| err(format!("{field}: not hex")))?;
    }
    Ok(out)
}

/// Lower case hex.
pub fn to_hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl Identity {
    /// Parses and validates an identity file.
    pub fn from_toml(s: &str) -> Result<Identity, Error> {
        let f: File = toml::from_str(s).map_err(|e| Error(format!("identity file: {e}")))?;
        let r = f.driver;
        ident("service_name", &r.service_name)?;
        ident("device_name", &r.device_name)?;
        text("display_name", &r.display_name)?;
        text("company", &r.company)?;
        text("product", &r.product)?;
        let parts: Vec<&str> = r.version.split('.').collect();
        if parts.len() != 4 {
            return err("version: use four numbers, for example 1.0.0.0");
        }
        let mut version = [0u16; 4];
        for (dst, p) in version.iter_mut().zip(&parts) {
            *dst = p
                .parse()
                .or_else(|_| err("version: each part must be 0 to 65535"))?;
        }
        let alt_ok = {
            let mut it = r.altitude.splitn(2, '.');
            let int = it.next().unwrap_or("");
            let frac = it.next();
            !int.is_empty()
                && int.len() <= 6
                && int.bytes().all(|b| b.is_ascii_digit())
                && frac.map_or(true, |f| {
                    !f.is_empty() && f.len() <= 8 && f.bytes().all(|b| b.is_ascii_digit())
                })
        };
        if !alt_ok {
            return err(
                "altitude: digits with an optional fractional part, for example 321450.4021",
            );
        }
        let report_public_key = hex32("report_public_key", &r.report_public_key)?;
        ed25519_dalek::VerifyingKey::from_bytes(&report_public_key)
            .or_else(|_| err("report_public_key: not a valid Ed25519 point"))?;
        Ok(Identity {
            service_name: r.service_name,
            device_name: r.device_name,
            display_name: r.display_name,
            company: r.company,
            product: r.product,
            version,
            altitude: r.altitude,
            report_public_key,
        })
    }

    /// Dotted version string.
    pub fn version_string(&self) -> String {
        let v = self.version;
        format!("{}.{}.{}.{}", v[0], v[1], v[2], v[3])
    }

    /// Path the agent opens: `\\.\<device_name>`.
    pub fn user_path(&self) -> String {
        format!(r"\\.\{}", self.device_name)
    }

    /// Checks that `seed` is the private half of the pinned key.
    pub fn check_seed(&self, seed: &[u8; 32]) -> Result<(), Error> {
        if public_key_of(seed) == self.report_public_key {
            Ok(())
        } else {
            err("VALKYR_REPORT_SEED does not match report_public_key in the identity file")
        }
    }

    /// `true` when the pinned key is the public development key.
    pub fn uses_dev_key(&self) -> bool {
        self.report_public_key == public_key_of(&dev_seed())
    }

    /// Placeholder values for the templates.
    pub fn vars(&self, date_mdy: &str) -> Vec<(&'static str, String)> {
        let v = self.version;
        vec![
            ("service_name", self.service_name.clone()),
            ("device_name", self.device_name.clone()),
            ("display_name", self.display_name.clone()),
            ("company", self.company.clone()),
            ("product", self.product.clone()),
            ("version", self.version_string()),
            (
                "version_commas",
                format!("{},{},{},{}", v[0], v[1], v[2], v[3]),
            ),
            (
                "driver_ver",
                format!("{date_mdy},{}", self.version_string()),
            ),
            ("altitude", self.altitude.clone()),
        ]
    }

    /// Generated Rust source with the identity constants for the driver.
    /// Strings are emitted as NUL terminated UTF-16 arrays so the driver
    /// can build `UNICODE_STRING`s without any conversion at run time.
    pub fn rust_consts(&self, seed: &[u8; 32]) -> Result<String, Error> {
        self.check_seed(seed)?;
        let w = |name: &str, s: &str| {
            let units: Vec<String> = s.encode_utf16().chain([0]).map(|u| u.to_string()).collect();
            format!("pub const {name}: &[u16] = &[{}];\n", units.join(", "))
        };
        let mut out = String::from("// Generated by valkyr-driver-identity. Do not edit.\n");
        out += &w("DEVICE_NAME", &format!(r"\Device\{}", self.device_name));
        out += &w(
            "SYMLINK_NAME",
            &format!(r"\DosDevices\{}", self.device_name),
        );
        out += &w("ALTITUDE", &self.altitude);
        out += &w("DEVICE_SDDL", DEVICE_SDDL);
        out += &format!("pub const DEV_KEY: bool = {};\n", self.uses_dev_key());
        out += &format!(
            "pub const REPORT_PUBLIC_KEY: [u8; 32] = {:?};\n",
            self.report_public_key
        );
        out += &format!("pub const REPORT_SEED: [u8; 32] = {:?};\n", seed);
        Ok(out)
    }
}

/// Ed25519 public key of a seed.
pub fn public_key_of(seed: &[u8; 32]) -> [u8; 32] {
    SigningKey::from_bytes(seed).verifying_key().to_bytes()
}

/// The public development seed (see [`DEV_SEED_LABEL`]).
pub fn dev_seed() -> [u8; 32] {
    Sha256::digest(DEV_SEED_LABEL.as_bytes()).into()
}

/// Replaces every `{{name}}` in `template`. Unknown or unclosed
/// placeholders are errors, so a typo cannot ship as literal braces.
pub fn render(template: &str, vars: &[(&str, String)]) -> Result<String, Error> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let j = after
            .find("}}")
            .ok_or_else(|| Error("unclosed placeholder".into()))?;
        let key = &after[..j];
        let val = vars
            .iter()
            .find(|(k, _)| *k == key)
            .ok_or_else(|| Error(format!("unknown placeholder {key}")))?;
        out.push_str(&val.1);
        rest = &after[j + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The INF template shipped with this crate.
pub const INF_TEMPLATE: &str = include_str!("../templates/sensor.inx");
/// The version resource template shipped with this crate.
pub const RC_TEMPLATE: &str = include_str!("../templates/version.rc");

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../identity.example.toml");

    #[test]
    fn example_parses_and_uses_dev_key() {
        let id = Identity::from_toml(EXAMPLE).unwrap();
        assert_eq!(id.version, [1, 0, 0, 0]);
        assert_eq!(id.user_path(), r"\\.\ExampleStudioGuard");
        assert!(
            id.uses_dev_key(),
            "example must pin the dev key: {}",
            to_hex(&public_key_of(&dev_seed()))
        );
        id.check_seed(&dev_seed()).unwrap();
        assert!(id.check_seed(&[1; 32]).is_err());
    }

    #[test]
    fn templates_render_fully() {
        let id = Identity::from_toml(EXAMPLE).unwrap();
        let vars = id.vars("12/04/2026");
        let inf = render(INF_TEMPLATE, &vars).unwrap();
        assert!(inf.contains("DriverVer   = 12/04/2026,1.0.0.0"));
        assert!(inf.contains("AddService = ExampleStudioGuard,,Sensor.Service"));
        assert!(!inf.contains("{{"));
        let rc = render(RC_TEMPLATE, &vars).unwrap();
        assert!(rc.contains("FILEVERSION 1,0,0,0"));
        let consts = id.rust_consts(&dev_seed()).unwrap();
        assert!(consts.contains("pub const DEV_KEY: bool = true;"));
        assert!(consts.contains("DEVICE_NAME: &[u16] = &[92, 68"));
    }

    #[test]
    fn render_rejects_unknown_and_unclosed() {
        assert!(render("{{nope}}", &[]).is_err());
        assert!(render("a {{x", &[("x", "1".into())]).is_err());
        assert_eq!(render("a{{x}}b", &[("x", "1".into())]).unwrap(), "a1b");
    }

    #[test]
    fn invalid_values_are_rejected() {
        let bad = [
            (
                "service_name = \"ExampleStudioGuard\"",
                "service_name = \"9bad\"",
            ),
            (
                "device_name = \"ExampleStudioGuard\"",
                "device_name = \"a b\"",
            ),
            (
                "display_name = \"Example Studio game protection sensor\"",
                "display_name = \"x\\\\y\"",
            ),
            ("version = \"1.0.0.0\"", "version = \"1.0.0\""),
            ("version = \"1.0.0.0\"", "version = \"1.0.0.70000\""),
            ("altitude = \"321450.4021\"", "altitude = \"12a\""),
            ("altitude = \"321450.4021\"", "altitude = \"1.\""),
        ];
        for (from, to) in bad {
            let s = EXAMPLE.replace(from, to);
            assert_ne!(s, EXAMPLE, "{from}");
            assert!(Identity::from_toml(&s).is_err(), "{to}");
        }
        let key_line = EXAMPLE
            .lines()
            .find(|l| l.starts_with("report_public_key"))
            .unwrap();
        let s = EXAMPLE.replace(key_line, "report_public_key = \"00\"");
        assert!(Identity::from_toml(&s).is_err());
        let s = EXAMPLE.replace("[driver]", "[driver]\nextra = 1");
        assert!(Identity::from_toml(&s).is_err());
    }

    #[test]
    fn hex_roundtrip() {
        let k = public_key_of(&[5; 32]);
        assert_eq!(hex32("k", &to_hex(&k)).unwrap(), k);
        assert!(hex32("k", &"zz".repeat(32)).is_err());
    }
}
