//! White noise from a hand-written xorshift PRNG.
//!
//! A tiny integer generator keeps the audio callback allocation-free and
//! deterministic (no `rand` crate). The distribution is uniform, which is what
//! "white" noise needs at this stage.

/// A white-noise source backed by an xorshift32 generator.
pub struct Noise {
    /// PRNG state; must never be zero.
    state: u32,
}

impl Noise {
    /// Creates a noise source. A zero seed is nudged to a non-zero value
    /// because xorshift collapses to all-zeros otherwise.
    pub fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0x1234_5678 } else { seed },
        }
    }

    /// Returns the next white-noise sample in `[-1, 1)`.
    pub fn next(&mut self) -> f32 {
        // xorshift32 — fast, no allocation, good enough for audio noise.
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        // Map u32 -> [-1, 1): scale to [0, 2) then shift.
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_in_range_and_varies() {
        let mut noise = Noise::new(1);
        let mut prev = noise.next();
        let mut changed = false;
        for _ in 0..10_000 {
            let s = noise.next();
            assert!((-1.0..1.0).contains(&s), "out of range: {s}");
            if s != prev {
                changed = true;
            }
            prev = s;
        }
        assert!(changed, "noise did not vary");
    }

    #[test]
    fn zero_seed_does_not_collapse() {
        let mut noise = Noise::new(0);
        // Should still produce non-constant output.
        let a = noise.next();
        let b = noise.next();
        assert!(a != 0.0 || b != 0.0);
    }

    #[test]
    fn roughly_zero_mean() {
        let mut noise = Noise::new(42);
        let n = 100_000;
        let mean: f32 = (0..n).map(|_| noise.next()).sum::<f32>() / n as f32;
        assert!(mean.abs() < 0.02, "mean too biased: {mean}");
    }
}
