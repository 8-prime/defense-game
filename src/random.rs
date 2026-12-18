//! Randomness for looks only: tiny, fast and not suited for anything else.

/// A xorshift generator.
pub struct VisualRng(u32);

/// Lets systems keep one in a `Local`.
impl Default for VisualRng {
    fn default() -> Self {
        Self::new(1)
    }
}

impl VisualRng {
    pub fn new(seed: u32) -> Self {
        // Xorshift gets stuck at 0.
        Self(seed.max(1))
    }

    pub fn next_u32(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    pub fn range(&mut self, min: f32, max: f32) -> f32 {
        let unit = (self.next_u32() >> 8) as f32 / (1 << 24) as f32;
        min + (max - min) * unit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_are_covered_but_never_left() {
        let mut rng = VisualRng::new(0);
        let values: Vec<f32> = (0..1000).map(|_| rng.range(-2.0, 3.0)).collect();
        assert!(values.iter().all(|value| (-2.0..=3.0).contains(value)));
        assert!(values.iter().any(|&value| value < -1.8));
        assert!(values.iter().any(|&value| value > 2.8));
    }
}
