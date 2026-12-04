//! Small internal randomness helpers (not a public API).
//!
//! Secrets (signing keys, nonces) always come from `getrandom`. The fast
//! generator below is only used for obfuscation keys and scheduling jitter,
//! where unpredictability to a casual observer is enough.

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static FALLBACK_COUNTER: AtomicU64 = AtomicU64::new(0x9e37_79b9_7f4a_7c15);

/// SplitMix64 finalizer: a fast, well mixing 64 bit permutation.
pub(crate) fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// 64 bits from the OS generator, or a best effort mix of time, a counter
/// and a stack address if the OS generator fails.
pub(crate) fn entropy_u64() -> u64 {
    let mut b = [0u8; 8];
    if getrandom::getrandom(&mut b).is_ok() {
        return u64::from_le_bytes(b);
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let count = FALLBACK_COUNTER.fetch_add(0x9e37_79b9_7f4a_7c15, Ordering::Relaxed);
    let addr = &b as *const [u8; 8] as usize as u64;
    mix64(nanos ^ count ^ addr.rotate_left(32))
}

/// SplitMix64 generator.
#[derive(Clone, Debug)]
pub(crate) struct SplitMix(u64);

impl SplitMix {
    pub(crate) fn new(seed: u64) -> Self {
        SplitMix(seed)
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        mix64(self.0)
    }
}

thread_local! {
    static FAST: Cell<u64> = Cell::new(entropy_u64());
}

/// Fast per thread generator seeded once from the OS.
pub(crate) fn fast_u64() -> u64 {
    FAST.with(|c| {
        let mut g = SplitMix::new(c.get());
        let v = g.next_u64();
        c.set(g.0);
        v
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generators_vary() {
        assert_ne!(fast_u64(), fast_u64());
        assert_ne!(entropy_u64(), entropy_u64());
        let mut a = SplitMix::new(1);
        let mut b = SplitMix::new(1);
        assert_eq!(a.next_u64(), b.next_u64());
    }
}
