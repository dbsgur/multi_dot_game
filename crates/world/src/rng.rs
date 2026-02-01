/// SplitMix64. 시드가 같으면 어느 컴퓨터에서나 같은 순서가 나온다.
pub(crate) struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 0 이상 `n` 미만.
    pub fn below(&mut self, n: usize) -> usize {
        ((u128::from(self.next()) * n as u128) >> 64) as usize
    }

    /// 0 이상 1 미만.
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// `chance`(0~1)의 확률로 `true`.
    pub fn hits(&mut self, chance: f64) -> bool {
        self.unit() < chance
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for last in (1..items.len()).rev() {
            items.swap(last, self.below(last + 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_gives_same_sequence_within_range() {
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        let mut seen = [false; 5];
        for _ in 0..200 {
            let n = a.below(5);
            assert_eq!(n, b.below(5));
            seen[n] = true;
        }
        assert_eq!(seen, [true; 5]);
    }

    #[test]
    fn chances_come_true_as_often_as_they_say() {
        let mut rng = Rng::new(7);
        for chance in [0.0, 0.001, 0.15, 0.8, 1.0] {
            let hits = (0..100_000).filter(|_| rng.hits(chance)).count();
            let off = (hits as f64 / 100_000.0 - chance).abs();
            assert!(off < 0.005, "{chance}: {hits}");
            assert!(chance == 0.0 || hits > 0);
            assert!(chance == 1.0 || hits < 100_000);
        }
    }
}
