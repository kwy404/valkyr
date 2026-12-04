//! Values that resist casual memory editing, and canaries that reveal it.
//!
//! A [`Protected`] value never sits in memory as plain text: it is stored
//! twice under two unrelated encodings with keys that change on every
//! write, plus a checksum. A memory scanner cannot find it by value, and
//! editing any stored word makes [`Protected::get`] return [`Tampered`].
//!
//! A [`Canary`] is the opposite: a decoy kept in plain text on purpose,
//! next to real values, that the game never changes. Memory editors that
//! search for a value find the decoy too; any change to it is a strong sign
//! of memory editing.
//!
//! This is obfuscation, not cryptography: it raises the cost of trivial
//! cheats and turns them into a detectable signal.

use crate::rng::{fast_u64, mix64};
use std::fmt;
use std::hint::black_box;
use std::marker::PhantomData;

/// Types that can be stored in a [`Protected`] or a [`Canary`]: a lossless
/// conversion to and from 64 bits.
pub trait Shield: Copy {
    /// Converts to raw bits.
    fn to_bits(self) -> u64;
    /// Converts back from raw bits produced by [`Shield::to_bits`].
    fn from_bits(bits: u64) -> Self;
}

impl Shield for i32 {
    fn to_bits(self) -> u64 {
        u64::from(self as u32)
    }
    fn from_bits(bits: u64) -> Self {
        bits as u32 as i32
    }
}

impl Shield for u32 {
    fn to_bits(self) -> u64 {
        u64::from(self)
    }
    fn from_bits(bits: u64) -> Self {
        bits as u32
    }
}

impl Shield for i64 {
    fn to_bits(self) -> u64 {
        self as u64
    }
    fn from_bits(bits: u64) -> Self {
        bits as i64
    }
}

impl Shield for u64 {
    fn to_bits(self) -> u64 {
        self
    }
    fn from_bits(bits: u64) -> Self {
        bits
    }
}

impl Shield for f32 {
    fn to_bits(self) -> u64 {
        u64::from(f32::to_bits(self))
    }
    fn from_bits(bits: u64) -> Self {
        f32::from_bits(bits as u32)
    }
}

impl Shield for f64 {
    fn to_bits(self) -> u64 {
        f64::to_bits(self)
    }
    fn from_bits(bits: u64) -> Self {
        f64::from_bits(bits)
    }
}

/// Error returned when a protected value was modified behind the game's
/// back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tampered;

impl fmt::Display for Tampered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("protected value was modified outside the game")
    }
}

impl std::error::Error for Tampered {}

fn rot_of(add_key: u64) -> u32 {
    ((add_key >> 58) as u32) | 1
}

fn checksum(bits: u64, xor_key: u64, add_key: u64) -> u64 {
    mix64(bits ^ xor_key.rotate_left(29) ^ add_key.wrapping_mul(0xd6e8_feb8_6659_fd93))
}

/// A value stored under two encodings and a checksum.
///
/// * xor encoding: `bits ^ xor_key`
/// * add-rotate encoding: `(bits + add_key).rotate_left(r)`, `r` derived
///   from `add_key`
///
/// Both keys are re-rolled on every write.
pub struct Protected<T: Shield> {
    xor_val: u64,
    xor_key: u64,
    add_val: u64,
    add_key: u64,
    check: u64,
    _marker: PhantomData<T>,
}

impl<T: Shield> Protected<T> {
    /// Stores `value`.
    pub fn new(value: T) -> Self {
        let mut p = Protected {
            xor_val: 0,
            xor_key: 0,
            add_val: 0,
            add_key: 0,
            check: 0,
            _marker: PhantomData,
        };
        p.set(value);
        p
    }

    /// Replaces the value with fresh keys.
    pub fn set(&mut self, value: T) {
        let bits = value.to_bits();
        let xor_key = fast_u64();
        let add_key = fast_u64();
        self.xor_key = xor_key;
        self.xor_val = bits ^ xor_key;
        self.add_key = add_key;
        self.add_val = bits.wrapping_add(add_key).rotate_left(rot_of(add_key));
        self.check = checksum(bits, xor_key, add_key);
    }

    /// Returns the value, or [`Tampered`] if the encodings disagree.
    pub fn get(&self) -> Result<T, Tampered> {
        let xor_key = black_box(self.xor_key);
        let add_key = black_box(self.add_key);
        let a = black_box(self.xor_val) ^ xor_key;
        let b = black_box(self.add_val)
            .rotate_right(rot_of(add_key))
            .wrapping_sub(add_key);
        if a != b || black_box(self.check) != checksum(a, xor_key, add_key) {
            return Err(Tampered);
        }
        let v = T::from_bits(a);
        if v.to_bits() != a {
            return Err(Tampered);
        }
        Ok(v)
    }

    /// Applies `f` to the current value and stores the result. Nothing is
    /// written when the value was tampered with.
    pub fn update<F: FnOnce(T) -> T>(&mut self, f: F) -> Result<T, Tampered> {
        let v = f(self.get()?);
        self.set(v);
        Ok(v)
    }

    /// Test only hook: flips bits in one stored word, as a memory editor
    /// would.
    #[cfg(test)]
    pub(crate) fn poke(&mut self, word: usize, xor: u64) {
        match word {
            0 => self.xor_val ^= xor,
            1 => self.xor_key ^= xor,
            2 => self.add_val ^= xor,
            3 => self.add_key ^= xor,
            _ => self.check ^= xor,
        }
    }
}

impl<T: Shield> Clone for Protected<T> {
    /// Clones with fresh keys (or a tampered copy stays tampered).
    fn clone(&self) -> Self {
        match self.get() {
            Ok(v) => Protected::new(v),
            Err(_) => Protected {
                xor_val: self.xor_val,
                xor_key: self.xor_key,
                add_val: self.add_val,
                add_key: self.add_key,
                check: self.check,
                _marker: PhantomData,
            },
        }
    }
}

impl<T: Shield + Default> Default for Protected<T> {
    fn default() -> Self {
        Protected::new(T::default())
    }
}

impl<T: Shield> fmt::Debug for Protected<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Protected(..)")
    }
}

/// A decoy value that must never change.
pub struct Canary<T: Shield> {
    decoy: T,
    sealed: u64,
    key: u64,
}

impl<T: Shield> Canary<T> {
    /// Places a decoy holding `decoy` in plain text. Pick a value a cheater
    /// would search for (for example the same number as the player's
    /// health).
    pub fn new(decoy: T) -> Self {
        let key = fast_u64();
        Canary {
            decoy,
            sealed: mix64(decoy.to_bits() ^ key),
            key,
        }
    }

    /// The decoy value.
    pub fn decoy(&self) -> T {
        black_box(self.decoy)
    }

    /// `true` while the decoy is intact; `false` means memory editing.
    pub fn check(&self) -> bool {
        let bits = black_box(self.decoy).to_bits();
        mix64(bits ^ black_box(self.key)) == black_box(self.sealed)
    }

    /// Test only hook: overwrites the decoy, as a memory editor would.
    #[cfg(test)]
    pub(crate) fn poke(&mut self, value: T) {
        self.decoy = value;
    }
}

impl<T: Shield> fmt::Debug for Canary<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Canary(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip<T: Shield + PartialEq + fmt::Debug>(values: &[T]) {
        for &v in values {
            let mut p = Protected::new(v);
            assert_eq!(p.get().unwrap().to_bits(), v.to_bits());
            p.set(v);
            assert_eq!(p.get().unwrap().to_bits(), v.to_bits());
            assert_eq!(p.clone().get().unwrap().to_bits(), v.to_bits());
        }
    }

    #[test]
    fn roundtrip_all_types() {
        roundtrip(&[0i32, 1, -1, i32::MIN, i32::MAX]);
        roundtrip(&[0u32, 7, u32::MAX]);
        roundtrip(&[0i64, -5, i64::MIN, i64::MAX]);
        roundtrip(&[0u64, 9, u64::MAX]);
        roundtrip(&[
            0.0f32,
            -0.0,
            1.5,
            f32::INFINITY,
            f32::NAN,
            f32::MIN_POSITIVE,
        ]);
        roundtrip(&[0.0f64, -2.25, f64::MAX, f64::NEG_INFINITY, f64::NAN]);
    }

    #[test]
    fn keys_rerolled_on_write() {
        let mut p = Protected::new(100i32);
        let before = (p.xor_val, p.add_val, p.xor_key);
        p.set(100);
        assert_ne!(before, (p.xor_val, p.add_val, p.xor_key));
        assert_ne!(p.xor_val, 100);
    }

    #[test]
    fn update_works() {
        let mut hp = Protected::new(100i32);
        assert_eq!(hp.update(|v| v - 30), Ok(70));
        assert_eq!(hp.get(), Ok(70));
        let mut speed = Protected::new(1.0f32);
        assert_eq!(speed.update(|v| v * 2.0), Ok(2.0));
        assert_eq!(Protected::<u64>::default().get(), Ok(0));
        assert_eq!(format!("{hp:?}"), "Protected(..)");
    }

    #[test]
    fn tampering_detected_in_every_word() {
        for word in 0..5 {
            for xor in [1u64, 0x8000_0000_0000_0000, 0xffff] {
                let mut p = Protected::new(1234i64);
                p.poke(word, xor);
                assert_eq!(p.get(), Err(Tampered), "word {word} xor {xor:x}");
                assert_eq!(p.update(|v| v + 1), Err(Tampered));
                assert_eq!(p.clone().get(), Err(Tampered));
            }
        }
    }

    #[test]
    fn consistent_double_edit_still_detected() {
        // A smarter editor rewrites both encodings consistently but cannot
        // fix the checksum without knowing the scheme.
        let mut p = Protected::new(5u32);
        let new_bits = 999u64;
        p.xor_val = new_bits ^ p.xor_key;
        p.add_val = new_bits
            .wrapping_add(p.add_key)
            .rotate_left(rot_of(p.add_key));
        assert_eq!(p.get(), Err(Tampered));
    }

    #[test]
    fn i32_garbage_upper_bits_detected() {
        let mut p = Protected::new(1i32);
        let bits = (1u64 << 40) | 1;
        p.xor_val = bits ^ p.xor_key;
        p.add_val = bits.wrapping_add(p.add_key).rotate_left(rot_of(p.add_key));
        p.check = checksum(bits, p.xor_key, p.add_key);
        assert_eq!(p.get(), Err(Tampered));
    }

    #[test]
    fn canary() {
        let mut c = Canary::new(100i32);
        assert!(c.check());
        assert_eq!(c.decoy(), 100);
        c.poke(9999);
        assert!(!c.check());
        let f = Canary::new(1.5f64);
        assert!(f.check());
        assert_eq!(format!("{f:?}"), "Canary(..)");
    }
}
