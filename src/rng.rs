/// A fast generator of random numbers that gives the same ones for the same seed.
/// It is not suitable for cryptography.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    /// Starts a sequence.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Any number.
    pub fn u64(&mut self) -> u64 {
        // SplitMix64, by Sebastiano Vigna.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number below `end`.
    ///
    /// # Panics
    ///
    /// Panics if `end` is zero.
    pub fn below(&mut self, end: u64) -> u64 {
        assert!(end > 0, "there is no number below zero");
        // The high half of the product. The bias is below end / 2^64.
        #[allow(clippy::cast_possible_truncation)]
        let high = ((u128::from(self.u64()) * u128::from(end)) >> 64) as u64;
        high
    }

    /// A number from 0 to 1, without reaching 1.
    #[allow(clippy::cast_precision_loss)]
    pub fn f64(&mut self) -> f64 {
        (self.u64() >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// Lower-case letters and digits.
    pub fn text(&mut self, length: usize) -> String {
        const LETTERS: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";
        (0..length)
            .map(|_| char::from(LETTERS[self.index(LETTERS.len())]))
            .collect()
    }

    /// Puts the items in a random order.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.index(i + 1));
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn index(&mut self, length: usize) -> usize {
        self.below(length as u64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_even_and_repeatable() {
        let mut rng = Rng::new(7);
        let mut counts = [0_i32; 10];
        for _ in 0..100_000 {
            counts[rng.index(10)] += 1;
            assert!((0.0..1.0).contains(&rng.f64()));
        }
        assert!(
            counts.iter().all(|c| (c - 10_000).abs() < 500),
            "{counts:?}"
        );
        assert_eq!(Rng::new(3).text(20), Rng::new(3).text(20));
        assert_eq!(Rng::new(3).text(20).len(), 20);
    }

    #[test]
    fn every_order_is_equally_likely() {
        let mut rng = Rng::new(1);
        let mut counts = std::collections::BTreeMap::new();
        for _ in 0..60_000 {
            let mut items = [1, 2, 3];
            rng.shuffle(&mut items);
            *counts.entry(items).or_insert(0_i32) += 1;
        }
        assert_eq!(counts.len(), 6);
        assert!(counts.values().all(|c| (c - 10_000).abs() < 500));
    }
}
