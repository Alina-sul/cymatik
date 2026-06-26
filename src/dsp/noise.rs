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
    pub fn tick(&mut self) -> f32 {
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
