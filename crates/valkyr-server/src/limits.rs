//! Per key rate limits (token buckets) and idempotency keys.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug)]
struct Bucket {
    tokens: f64,
    last_ms: u64,
}

/// Token buckets keyed by API key name.
#[derive(Debug, Default)]
pub struct RateLimiter {
    buckets: Mutex<HashMap<String, Bucket>>,
}

impl RateLimiter {
    /// Takes one token for `key`. `rate` tokens per second refill a bucket
    /// of `burst` tokens; `rate == 0` disables the limit. Returns the
    /// seconds to wait (`Retry-After`) when the bucket is empty.
    ///
    /// # Errors
    /// `Err(seconds)` when the request is over the limit.
    pub fn check(&self, key: &str, rate: f64, burst: f64, now_ms: u64) -> Result<(), u64> {
        if rate <= 0.0 {
            return Ok(());
        }
        let burst = burst.max(1.0);
        let mut m = self.buckets.lock().unwrap_or_else(|p| p.into_inner());
        let b = m.entry(key.to_string()).or_insert(Bucket {
            tokens: burst,
            last_ms: now_ms,
        });
        let dt = now_ms.saturating_sub(b.last_ms) as f64 / 1000.0;
        b.tokens = (b.tokens + dt * rate).min(burst);
        b.last_ms = b.last_ms.max(now_ms);
        if b.tokens >= 1.0 {
            b.tokens -= 1.0;
            Ok(())
        } else {
            Err((((1.0 - b.tokens) / rate).ceil() as u64).max(1))
        }
    }
}

/// A stored response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredReply {
    /// Status.
    pub status: u16,
    /// Content type.
    pub content_type: String,
    /// Body (JSON text or empty).
    pub body: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    fingerprint: String,
    at_ms: u64,
    reply: Option<StoredReply>,
}

/// Outcome of [`Idempotency::begin`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Begin {
    /// First use: run the request, then call [`Idempotency::finish`].
    Fresh,
    /// Seen before with the same request: replay this response.
    Replay(StoredReply),
    /// Seen before with a different request.
    Mismatch,
    /// The first request with this key is still running.
    InFlight,
}

/// Responses stored by `(key name, Idempotency-Key)`.
#[derive(Debug, Default)]
pub struct Idempotency {
    entries: Mutex<BTreeMap<String, Entry>>,
}

/// Fingerprint of a request: method, path, query and body.
pub fn fingerprint(method: &str, path: &str, query: &str, body: &[u8]) -> String {
    let mut h = Sha256::new();
    for part in [method.as_bytes(), path.as_bytes(), query.as_bytes(), body] {
        h.update((part.len() as u64).to_le_bytes());
        h.update(part);
    }
    crate::hex::encode(&h.finalize())
}

/// True for 1 to 255 visible ASCII characters.
pub fn valid_key(k: &str) -> bool {
    !k.is_empty() && k.len() <= 255 && k.bytes().all(|b| (0x21..=0x7e).contains(&b))
}

fn slot(principal: &str, key: &str) -> String {
    format!("{principal}\u{0}{key}")
}

impl Idempotency {
    /// Reserves `key` for a request, or returns what to do instead.
    pub fn begin(
        &self,
        principal: &str,
        key: &str,
        fp: &str,
        now_ms: u64,
        ttl_ms: u64,
        max: usize,
    ) -> Begin {
        let mut m = self.entries.lock().unwrap_or_else(|p| p.into_inner());
        let s = slot(principal, key);
        if let Some(e) = m.get(&s) {
            if now_ms.saturating_sub(e.at_ms) <= ttl_ms {
                if e.fingerprint != fp {
                    return Begin::Mismatch;
                }
                return match &e.reply {
                    Some(r) => Begin::Replay(r.clone()),
                    None => Begin::InFlight,
                };
            }
        }
        m.insert(
            s,
            Entry {
                fingerprint: fp.to_string(),
                at_ms: now_ms,
                reply: None,
            },
        );
        if m.len() > max {
            Self::evict(&mut m, now_ms, ttl_ms, max);
        }
        Begin::Fresh
    }

    fn evict(m: &mut BTreeMap<String, Entry>, now_ms: u64, ttl_ms: u64, max: usize) {
        m.retain(|_, e| now_ms.saturating_sub(e.at_ms) <= ttl_ms);
        if m.len() > max {
            let mut ages: Vec<(u64, String)> =
                m.iter().map(|(k, e)| (e.at_ms, k.clone())).collect();
            ages.sort();
            for (_, k) in ages.into_iter().take(m.len() - max) {
                m.remove(&k);
            }
        }
    }

    /// Stores the response of a fresh request (`None` forgets the key, for
    /// responses that must not be replayed such as 5xx).
    pub fn finish(&self, principal: &str, key: &str, reply: Option<StoredReply>) {
        let mut m = self.entries.lock().unwrap_or_else(|p| p.into_inner());
        let s = slot(principal, key);
        match reply {
            Some(r) => {
                if let Some(e) = m.get_mut(&s) {
                    e.reply = Some(r);
                }
            }
            None => {
                m.remove(&s);
            }
        }
    }

    /// Drops expired entries.
    pub fn prune(&self, now_ms: u64, ttl_ms: u64) {
        let mut m = self.entries.lock().unwrap_or_else(|p| p.into_inner());
        m.retain(|_, e| now_ms.saturating_sub(e.at_ms) <= ttl_ms);
    }

    /// Completed entries as JSON (for persistence).
    pub fn to_json(&self) -> serde_json::Result<Vec<u8>> {
        let m = self.entries.lock().unwrap_or_else(|p| p.into_inner());
        let done: BTreeMap<&String, &Entry> = m.iter().filter(|(_, e)| e.reply.is_some()).collect();
        serde_json::to_vec(&done)
    }

    /// Loads entries saved by [`Idempotency::to_json`].
    ///
    /// # Errors
    /// Invalid JSON.
    pub fn load_json(&self, s: &str) -> serde_json::Result<()> {
        let loaded: BTreeMap<String, Entry> = serde_json::from_str(s)?;
        *self.entries.lock().unwrap_or_else(|p| p.into_inner()) = loaded;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_refills() {
        let r = RateLimiter::default();
        assert!(r.check("a", 1.0, 2.0, 0).is_ok());
        assert!(r.check("a", 1.0, 2.0, 0).is_ok());
        assert_eq!(r.check("a", 1.0, 2.0, 0), Err(1));
        assert!(r.check("b", 1.0, 2.0, 0).is_ok(), "per key");
        assert!(r.check("a", 1.0, 2.0, 1000).is_ok());
        assert_eq!(r.check("a", 0.5, 2.0, 1000), Err(2));
        assert!(r.check("a", 0.0, 0.0, 1000).is_ok(), "disabled");
    }

    #[test]
    fn idempotency() {
        let i = Idempotency::default();
        let fp = fingerprint("POST", "/v1/bans", "", b"{}");
        assert_ne!(fp, fingerprint("POST", "/v1/bans", "", b"{ }"));
        assert_eq!(i.begin("k", "x", &fp, 0, 100, 10), Begin::Fresh);
        assert_eq!(i.begin("k", "x", &fp, 1, 100, 10), Begin::InFlight);
        let r = StoredReply {
            status: 201,
            content_type: "application/json".into(),
            body: "{}".into(),
        };
        i.finish("k", "x", Some(r.clone()));
        assert_eq!(i.begin("k", "x", &fp, 2, 100, 10), Begin::Replay(r));
        assert_eq!(i.begin("k", "x", "other", 2, 100, 10), Begin::Mismatch);
        assert_eq!(i.begin("other-key", "x", "other", 2, 100, 10), Begin::Fresh);
        assert_eq!(
            i.begin("k", "x", "other", 500, 100, 10),
            Begin::Fresh,
            "expired"
        );
        let saved = i.to_json().unwrap();
        let j = Idempotency::default();
        j.load_json(std::str::from_utf8(&saved).unwrap()).unwrap();
        for n in 0..20 {
            i.begin("k", &format!("n{n}"), &fp, 600 + n, 1000, 10);
        }
        assert!(i.entries.lock().unwrap().len() <= 10);
        assert!(valid_key("abc-123") && !valid_key("a b") && !valid_key(""));
    }
}
