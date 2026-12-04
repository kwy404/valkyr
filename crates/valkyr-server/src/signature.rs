//! Webhook signatures.
//!
//! Every webhook request carries
//!
//! ```text
//! Valkyr-Signature: t=<unix_ms>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>
//! ```
//!
//! Receivers recompute the HMAC over the exact bytes they received, compare
//! in constant time, and reject the request when `|now - t|` is larger than
//! five minutes ([`DEFAULT_TOLERANCE_MS`]) so a captured request cannot be
//! replayed later. Several `v1=` entries may appear (for example during a
//! secret rotation); one matching entry is enough.
//!
//! ```
//! use valkyr_server::signature::{sign_header, verify_signature, DEFAULT_TOLERANCE_MS};
//! let body = br#"{"id":"evt_1","type":"verdict","created_ms":1,"data":{}}"#;
//! let header = sign_header(b"my-shared-secret", 1_700_000_000_000, body);
//! assert!(verify_signature(b"my-shared-secret", &header, body, 1_700_000_001_000, DEFAULT_TOLERANCE_MS).is_ok());
//! ```

use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::fmt;

/// Maximum accepted clock difference between sender and receiver.
pub const DEFAULT_TOLERANCE_MS: u64 = 5 * 60 * 1000;

type HmacSha256 = Hmac<Sha256>;

/// Why a signature was rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignatureError {
    /// The header does not have the `t=...,v1=...` shape.
    Malformed(String),
    /// The timestamp is too far from the receiver clock.
    Stale {
        /// Timestamp in the header.
        timestamp_ms: u64,
        /// Receiver clock.
        now_ms: u64,
        /// Accepted difference.
        tolerance_ms: u64,
    },
    /// No `v1` entry matches the body and secret.
    Mismatch,
}

impl fmt::Display for SignatureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SignatureError::Malformed(m) => write!(f, "malformed signature header: {m}"),
            SignatureError::Stale {
                timestamp_ms,
                now_ms,
                tolerance_ms,
            } => write!(
                f,
                "stale timestamp: t={timestamp_ms} is {} ms away from now={now_ms} (tolerance {tolerance_ms} ms)",
                timestamp_ms.abs_diff(*now_ms)
            ),
            SignatureError::Mismatch => f.write_str("signature does not match the body"),
        }
    }
}

impl std::error::Error for SignatureError {}

fn mac(secret: &[u8], t_ms: u64, body: &[u8]) -> HmacSha256 {
    let mut m = HmacSha256::new_from_slice(secret).expect("hmac accepts any key length");
    m.update(t_ms.to_string().as_bytes());
    m.update(b".");
    m.update(body);
    m
}

/// Hex HMAC-SHA256 of `"<t_ms>.<body>"`.
pub fn sign(secret: &[u8], t_ms: u64, body: &[u8]) -> String {
    crate::hex::encode(&mac(secret, t_ms, body).finalize().into_bytes())
}

/// Full `Valkyr-Signature` header value.
pub fn sign_header(secret: &[u8], t_ms: u64, body: &[u8]) -> String {
    format!("t={t_ms},v1={}", sign(secret, t_ms, body))
}

/// Verifies a `Valkyr-Signature` header against the raw body.
///
/// # Errors
/// [`SignatureError::Malformed`] for a bad header, [`SignatureError::Stale`]
/// when `|now_ms - t| > tolerance_ms`, [`SignatureError::Mismatch`] when no
/// `v1` entry matches.
pub fn verify_signature(
    secret: &[u8],
    header: &str,
    body: &[u8],
    now_ms: u64,
    tolerance_ms: u64,
) -> Result<(), SignatureError> {
    let mut t: Option<u64> = None;
    let mut sigs: Vec<Vec<u8>> = Vec::new();
    for part in header.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (k, v) = part
            .split_once('=')
            .ok_or_else(|| SignatureError::Malformed(format!("'{part}' has no '='")))?;
        match k.trim() {
            "t" => {
                if t.is_some() {
                    return Err(SignatureError::Malformed("two timestamps".into()));
                }
                t = Some(v.trim().parse().map_err(|_| {
                    SignatureError::Malformed(format!("timestamp '{v}' is not a number"))
                })?);
            }
            "v1" => {
                let b = crate::hex::decode(v.trim())
                    .filter(|b| b.len() == 32)
                    .ok_or_else(|| SignatureError::Malformed("v1 is not 64 hex digits".into()))?;
                sigs.push(b);
            }
            // Unknown schemes are ignored so new versions can be added.
            _ => {}
        }
    }
    let t = t.ok_or_else(|| SignatureError::Malformed("missing t=".into()))?;
    if sigs.is_empty() {
        return Err(SignatureError::Malformed("missing v1=".into()));
    }
    if t.abs_diff(now_ms) > tolerance_ms {
        return Err(SignatureError::Stale {
            timestamp_ms: t,
            now_ms,
            tolerance_ms,
        });
    }
    let mut ok = false;
    for s in &sigs {
        // verify_slice compares in constant time.
        if mac(secret, t, body).verify_slice(s).is_ok() {
            ok = true;
        }
    }
    if ok {
        Ok(())
    } else {
        Err(SignatureError::Mismatch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"0123456789abcdef0123456789abcdef";
    const BODY: &[u8] = br#"{"id":"evt_1","type":"verdict","created_ms":5,"data":{"x":1}}"#;
    const T: u64 = 1_750_000_000_000;

    #[test]
    fn known_vector() {
        // HMAC-SHA256(key="key", "1.hello") computed independently.
        let h = sign(b"key", 1, b"hello");
        assert_eq!(h.len(), 64);
        assert_eq!(sign_header(b"key", 1, b"hello"), format!("t=1,v1={h}"));
        assert_eq!(
            h,
            "9233658ef5e21fe59dba8abb099c978547d7626f87090a6a585c26a2a98a91f8"
        );
    }

    #[test]
    fn accepts_valid() {
        let h = sign_header(SECRET, T, BODY);
        assert_eq!(
            verify_signature(SECRET, &h, BODY, T + 1000, DEFAULT_TOLERANCE_MS),
            Ok(())
        );
        assert_eq!(
            verify_signature(SECRET, &h, BODY, T - 1000, DEFAULT_TOLERANCE_MS),
            Ok(())
        );
        // Extra unknown scheme and a second, wrong v1 are tolerated.
        let h2 = format!("{h},v1={},v0=abc", "00".repeat(32));
        assert_eq!(
            verify_signature(SECRET, &h2, BODY, T, DEFAULT_TOLERANCE_MS),
            Ok(())
        );
    }

    #[test]
    fn rejects_tampered_body() {
        let h = sign_header(SECRET, T, BODY);
        let mut body = BODY.to_vec();
        let n = body.len();
        body[n - 3] = b'2';
        assert_eq!(
            verify_signature(SECRET, &h, &body, T, DEFAULT_TOLERANCE_MS),
            Err(SignatureError::Mismatch)
        );
        assert_eq!(
            verify_signature(b"another secret!!", &h, BODY, T, DEFAULT_TOLERANCE_MS),
            Err(SignatureError::Mismatch)
        );
    }

    #[test]
    fn rejects_changed_timestamp() {
        let h = sign_header(SECRET, T, BODY);
        let forged = h.replace(&T.to_string(), &(T + 1).to_string());
        assert_eq!(
            verify_signature(SECRET, &forged, BODY, T, DEFAULT_TOLERANCE_MS),
            Err(SignatureError::Mismatch)
        );
    }

    #[test]
    fn rejects_stale() {
        let h = sign_header(SECRET, T, BODY);
        let late = T + DEFAULT_TOLERANCE_MS + 1;
        assert!(matches!(
            verify_signature(SECRET, &h, BODY, late, DEFAULT_TOLERANCE_MS),
            Err(SignatureError::Stale { .. })
        ));
        let early = T - DEFAULT_TOLERANCE_MS - 1;
        assert!(matches!(
            verify_signature(SECRET, &h, BODY, early, DEFAULT_TOLERANCE_MS),
            Err(SignatureError::Stale { .. })
        ));
        assert!(verify_signature(
            SECRET,
            &h,
            BODY,
            T + DEFAULT_TOLERANCE_MS,
            DEFAULT_TOLERANCE_MS
        )
        .is_ok());
    }

    #[test]
    fn rejects_malformed() {
        for h in [
            "",
            "t=1",
            "v1=00",
            "t=x,v1=00",
            "t=1,v1=zz",
            "t=1,v1=0011",
            "garbage",
            "t=1,t=2,v1=00",
        ] {
            assert!(
                matches!(
                    verify_signature(SECRET, h, BODY, 1, DEFAULT_TOLERANCE_MS),
                    Err(SignatureError::Malformed(_))
                ),
                "{h}"
            );
        }
    }
}
