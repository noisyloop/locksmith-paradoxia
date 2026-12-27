//! Our own small random generator (PCG, 32 bits out of 64).
//!
//! The same seed always gives the same numbers, so any lock can be replayed
//! from its seed. It is a plain struct and not a global, so each lock owns the
//! numbers it was made from and nothing else can disturb them.

const MUL: u64 = 6_364_136_223_846_793_005;
const INC: u64 = 1_442_695_040_888_963_407;

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_add(INC).wrapping_mul(MUL).wrapping_add(INC))
    }

    pub fn next(&mut self) -> u32 {
        let old = self.0;
        self.0 = old.wrapping_mul(MUL).wrapping_add(INC);
        ((((old >> 18) ^ old) >> 27) as u32).rotate_right((old >> 59) as u32)
    }

    /// A whole number from 0 up to, but not including, `n`.
    pub fn below(&mut self, n: usize) -> usize {
        // Multiply-and-shift spreads the 32 bits over 0..n without a slow division.
        ((self.next() as u64 * n as u64) >> 32) as usize
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * (self.next() as f64 / 4_294_967_296.0) as f32
    }

    /// 0..n in a random order (Fisher-Yates).
    pub fn shuffled(&mut self, n: usize) -> Vec<usize> {
        let mut v: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            v.swap(i, self.below(i + 1));
        }
        v
    }
}

/// A seed nobody chose. Rust seeds its hash maps from the operating system's
/// randomness, so borrowing that saves a dependency. Six digits, so it
/// is easy to read off the screen when you want to study one lock in a test.
pub fn fresh_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish() % 1_000_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_always_gives_the_same_numbers() {
        let take = |s| {
            let mut r = Rng::new(s);
            [r.next(), r.next(), r.next()]
        };
        assert_eq!(take(42), take(42));
        assert_ne!(take(42), take(43));
        // Written down on purpose: if this changes, every old seed means a new lock.
        assert_eq!(take(42)[0], 3270867926);
    }

    #[test]
    fn shuffles_keep_every_number() {
        let mut r = Rng::new(7);
        for _ in 0..100 {
            let mut v = r.shuffled(5);
            v.sort();
            assert_eq!(v, [0, 1, 2, 3, 4]);
        }
    }
}
