//! Trusted manifest signing keys compiled into the binary.
//!
//! The release key comes from the `VALKYR_RELEASE_PUBKEY` environment
//! variable at build time (set by the release workflow from a repository
//! variable) or else from `keys/release.pub`. The development key in
//! `keys/dev.pub` is trusted only with the `dev-key` feature.

use crate::hex;
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};

const RELEASE_PUB_FILE: &str = include_str!("../keys/release.pub");
#[cfg(any(feature = "dev-key", test))]
const DEV_PUB_FILE: &str = include_str!("../keys/dev.pub");

/// First non comment, non empty line of a key file.
pub fn key_line(text: &str) -> Option<&str> {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
}

/// Parses a hex public key.
pub fn parse_public(text: &str) -> Option<VerifyingKey> {
    let bytes = hex::decode_array::<32>(key_line(text)?)?;
    VerifyingKey::from_bytes(&bytes).ok()
}

/// Keys this build trusts, release key first.
pub fn trusted() -> Vec<VerifyingKey> {
    let mut out = Vec::new();
    let release = option_env!("VALKYR_RELEASE_PUBKEY")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(RELEASE_PUB_FILE);
    if let Some(k) = parse_public(release) {
        out.push(k);
    }
    #[cfg(feature = "dev-key")]
    if let Some(k) = parse_public(DEV_PUB_FILE) {
        out.push(k);
    }
    out
}

/// True when this build trusts the development key.
pub fn dev_key_enabled() -> bool {
    cfg!(feature = "dev-key")
}

/// Reads a signing key: 64 hex digits (the 32 byte seed), optionally after
/// comment lines.
pub fn parse_secret(text: &str) -> Option<SigningKey> {
    let seed = hex::decode_array::<32>(key_line(text)?)?;
    Some(SigningKey::from_bytes(&seed))
}

/// Creates a fresh key pair: (secret seed hex, public key hex).
///
/// # Errors
/// The OS random source failed.
pub fn generate() -> Result<(String, String), String> {
    let mut seed = [0u8; 32];
    getrandom::getrandom(&mut seed).map_err(|e| e.to_string())?;
    let k = SigningKey::from_bytes(&seed);
    Ok((
        hex::encode(&seed),
        hex::encode(k.verifying_key().as_bytes()),
    ))
}

/// Signs bytes, returning the 128 hex digit signature.
pub fn sign_hex(key: &SigningKey, bytes: &[u8]) -> String {
    hex::encode(&key.sign(bytes).to_bytes())
}

/// Helpers for tests in this crate.
#[cfg(test)]
pub mod tests_support {
    pub use super::sign_hex;
    use ed25519_dalek::SigningKey;

    /// The development key (keys/dev.key), never used for releases.
    pub fn dev_signing_key() -> SigningKey {
        super::parse_secret(include_str!("../keys/dev.key")).expect("dev key")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dev_key_files_match() {
        let k = tests_support::dev_signing_key();
        assert_eq!(
            super::parse_public(super::DEV_PUB_FILE).unwrap(),
            k.verifying_key()
        );
    }
    use super::tests_support;

    #[test]
    fn release_file_parses_or_is_empty() {
        let line = super::key_line(super::RELEASE_PUB_FILE);
        if let Some(l) = line {
            assert!(
                super::parse_public(l).is_some(),
                "keys/release.pub is malformed"
            );
        }
    }
}
