//! Bearer key authentication with roles.
//!
//! Keys are compared through their SHA-256 digests in constant time, and
//! every configured key is checked on each request so the time taken does
//! not reveal which key matched.

use crate::config::KeyConfig;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// What a key may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Submit telemetry, manage client sessions, poll actions.
    Ingest,
    /// Query trust, verdicts and evidence.
    Read,
    /// Jury endpoints.
    Review,
    /// Bans, warnings, kicks, appeals and account links.
    Moderator,
    /// Everything.
    Admin,
}

impl Role {
    /// Lowercase name.
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Ingest => "ingest",
            Role::Read => "read",
            Role::Review => "review",
            Role::Moderator => "moderator",
            Role::Admin => "admin",
        }
    }
}

/// An authenticated caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Principal {
    /// Key name from the configuration.
    pub name: String,
    /// Granted roles.
    pub roles: Vec<Role>,
    /// Juror id bound to the key.
    pub juror: Option<u64>,
}

impl Principal {
    /// True when the key holds `role` or `admin`.
    pub fn has(&self, role: Role) -> bool {
        self.roles.contains(&Role::Admin) || self.roles.contains(&role)
    }

    /// True for admin keys.
    pub fn is_admin(&self) -> bool {
        self.roles.contains(&Role::Admin)
    }
}

/// Why authentication failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthError {
    /// No `Authorization: Bearer` header.
    Missing,
    /// The key is not known.
    Invalid,
}

/// Configured keys.
#[derive(Clone, Debug, Default)]
pub struct KeyStore {
    entries: Vec<([u8; 32], Principal)>,
}

fn digest(s: &[u8]) -> [u8; 32] {
    Sha256::digest(s).into()
}

/// Constant time equality of two digests.
pub fn ct_eq(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut d = 0u8;
    for i in 0..32 {
        d |= a[i] ^ b[i];
    }
    d == 0
}

/// Extracts the token of an `Authorization: Bearer <token>` header value.
pub fn bearer(header: &str) -> Option<&str> {
    let h = header.trim();
    let (scheme, rest) = h.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let t = rest.trim();
    (!t.is_empty()).then_some(t)
}

impl KeyStore {
    /// Builds the store from the configuration.
    pub fn new(keys: &[KeyConfig]) -> KeyStore {
        KeyStore {
            entries: keys
                .iter()
                .map(|k| {
                    (
                        digest(k.key.as_bytes()),
                        Principal {
                            name: k.name.clone(),
                            roles: k.all_roles(),
                            juror: k.juror,
                        },
                    )
                })
                .collect(),
        }
    }

    /// Builds the store from stored key records (SHA-256 digests). Unknown
    /// role names are ignored.
    pub fn from_records(keys: &[crate::storage::KeyRecord]) -> KeyStore {
        KeyStore {
            entries: keys
                .iter()
                .map(|k| {
                    (
                        k.key_sha256,
                        Principal {
                            name: k.name.clone(),
                            roles: k
                                .roles
                                .iter()
                                .filter_map(|r| {
                                    serde_json::from_value(serde_json::Value::String(r.clone()))
                                        .ok()
                                })
                                .collect(),
                            juror: k.juror,
                        },
                    )
                })
                .collect(),
        }
    }

    /// Resolves the value of an `Authorization` header.
    ///
    /// # Errors
    /// [`AuthError::Missing`] without a bearer token, [`AuthError::Invalid`]
    /// for an unknown token.
    pub fn authenticate(&self, header: Option<&str>) -> Result<&Principal, AuthError> {
        let token = header.and_then(bearer).ok_or(AuthError::Missing)?;
        let d = digest(token.as_bytes());
        let mut found = None;
        for (k, p) in &self.entries {
            if ct_eq(k, &d) && found.is_none() {
                found = Some(p);
            }
        }
        found.ok_or(AuthError::Invalid)
    }

    /// Number of keys.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True without keys.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Checks a bearer header against a single expected token (used for the
/// optional metrics token).
pub fn token_matches(header: Option<&str>, expected: &str) -> bool {
    match header.and_then(bearer) {
        Some(t) => ct_eq(&digest(t.as_bytes()), &digest(expected.as_bytes())),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str, key: &str, roles: Vec<Role>, juror: Option<u64>) -> KeyConfig {
        KeyConfig {
            name: name.into(),
            key: key.into(),
            role: None,
            roles,
            juror,
            rate_per_sec: None,
            rate_burst: None,
        }
    }

    #[test]
    fn resolves_keys_and_roles() {
        let ks = KeyStore::new(&[
            key("game", "ingest-key-0123456789", vec![Role::Ingest], None),
            key("ops", "admin-key-0123456789", vec![Role::Admin], None),
            key("j", "juror-key-0123456789", vec![Role::Review], Some(4)),
        ]);
        assert_eq!(ks.len(), 3);
        let g = ks
            .authenticate(Some("Bearer ingest-key-0123456789"))
            .unwrap();
        assert_eq!(g.name, "game");
        assert!(g.has(Role::Ingest));
        assert!(!g.has(Role::Read));
        assert!(!g.has(Role::Admin));
        let a = ks
            .authenticate(Some("bearer   admin-key-0123456789 "))
            .unwrap();
        assert!(a.has(Role::Read) && a.has(Role::Review) && a.is_admin());
        let j = ks
            .authenticate(Some("Bearer juror-key-0123456789"))
            .unwrap();
        assert_eq!(j.juror, Some(4));
        assert_eq!(ks.authenticate(None), Err(AuthError::Missing));
        assert_eq!(ks.authenticate(Some("Basic abc")), Err(AuthError::Missing));
        assert_eq!(ks.authenticate(Some("Bearer ")), Err(AuthError::Missing));
        assert_eq!(
            ks.authenticate(Some("Bearer ingest-key-012345678")),
            Err(AuthError::Invalid)
        );
    }

    #[test]
    fn metrics_token() {
        assert!(token_matches(
            Some("Bearer abcdefabcdefabcdef"),
            "abcdefabcdefabcdef"
        ));
        assert!(!token_matches(
            Some("Bearer abcdefabcdefabcdex"),
            "abcdefabcdefabcdef"
        ));
        assert!(!token_matches(None, "abcdefabcdefabcdef"));
    }
}
