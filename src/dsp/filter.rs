//! Biquad filter (RBJ cookbook) with low-pass / high-pass / band-pass modes.
//!
//! Coefficients follow Robert Bristow-Johnson's audio EQ cookbook. Processing
//! uses the Direct Form II Transposed structure, which is numerically friendly
//! and needs only two state words. Coefficients are recomputed when the filter
//! parameters change (cheaply, once per audio block) rather than per sample.

/// The available filter responses (low-pass, high-pass, band-pass).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FilterType {
    #[default]
    Low,
    High,
    Band,
}

impl FilterType {
    /// Maps a small integer to a filter type (for param transport). Out-of-range
    /// values fall back to `Low`.
    pub fn from_index(index: u8) -> Self {
        match index {
            1 => FilterType::High,
            2 => FilterType::Band,
            _ => FilterType::Low,
        }
    }
}

/// A single biquad section.
pub struct Biquad {
    sample_rate: f32,
    // Feed-forward / feed-back coefficients (already normalized by a0).
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    // DF2T state.
    z1: f32,
    z2: f32,
}

impl Biquad {
    /// Creates a biquad at the given sample rate, defaulting to a wide-open
    /// low-pass so it passes signal before the first `set`.
    pub fn new(sample_rate: f32) -> Self {
        let mut f = Self {
            sample_rate,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        f.set(FilterType::Low, 20_000.0, 0.707);
        f
    }

    /// Clears the internal state (e.g. on note-on) to avoid carrying tails.
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Recomputes coefficients for `kind` at `cutoff_hz` with quality `q`.
    /// `cutoff_hz` is clamped to a stable range and `q` to `[0.1, 25]`.
    pub fn set(&mut self, kind: FilterType, cutoff_hz: f32, q: f32) {
        let nyquist = self.sample_rate * 0.5;
        let cutoff = cutoff_hz.clamp(20.0, nyquist * 0.99);
        let q = q.clamp(0.1, 25.0);

        let w0 = std::f32::consts::TAU * cutoff / self.sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);

        // a0 normalizes every other coefficient.
        let a0 = 1.0 + alpha;
        let (b0, b1, b2) = match kind {
            FilterType::Low => {
                let b1 = 1.0 - cos_w0;
                (b1 * 0.5, b1, b1 * 0.5)
            }
            FilterType::High => {
                let b1 = -(1.0 + cos_w0);
                ((1.0 + cos_w0) * 0.5, b1, (1.0 + cos_w0) * 0.5)
            }
            // Constant 0 dB peak-gain band-pass.
            FilterType::Band => (alpha, 0.0, -alpha),
        };

        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    /// Processes one input sample and returns the filtered output.
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    #[test]
    fn index_maps_expected() {
        assert_eq!(FilterType::from_index(0), FilterType::Low);
        assert_eq!(FilterType::from_index(1), FilterType::High);
        assert_eq!(FilterType::from_index(2), FilterType::Band);
        assert_eq!(FilterType::from_index(7), FilterType::Low);
    }

    /// Steady-state gain of the filter at a given input frequency, measured as
    /// peak output amplitude after the transient settles.
    fn measure_gain(kind: FilterType, cutoff: f32, q: f32, test_hz: f32) -> f32 {
        let mut f = Biquad::new(SR);
        f.set(kind, cutoff, q);
        let mut phase = 0.0f32;
        let inc = test_hz / SR;
        let mut peak = 0.0f32;
        for i in 0..(SR as usize / 2) {
            let x = (phase * std::f32::consts::TAU).sin();
            phase += inc;
            if phase >= 1.0 {
                phase -= 1.0;
            }
            let y = f.process(x);
            // Ignore the first 10 ms of transient.
            if i > (SR as usize / 100) {
                peak = peak.max(y.abs());
            }
        }
        peak
    }

    #[test]
    fn lowpass_passes_lows_blocks_highs() {
        let low = measure_gain(FilterType::Low, 1_000.0, 0.707, 100.0);
        let high = measure_gain(FilterType::Low, 1_000.0, 0.707, 12_000.0);
        assert!(low > 0.7, "low band too quiet: {low}");
        assert!(high < 0.1, "high band not attenuated: {high}");
        assert!(low > high);
    }

    #[test]
    fn highpass_passes_highs_blocks_lows() {
        let low = measure_gain(FilterType::High, 1_000.0, 0.707, 100.0);
        let high = measure_gain(FilterType::High, 1_000.0, 0.707, 12_000.0);
        assert!(high > 0.7, "high band too quiet: {high}");
        assert!(low < 0.1, "low band not attenuated: {low}");
    }

    #[test]
    fn stays_stable_on_noise() {
        // White-ish input must not blow up, even at high resonance.
        let mut f = Biquad::new(SR);
        f.set(FilterType::Band, 800.0, 25.0);
        let mut state = 0x9e37_79b9u32;
        for _ in 0..SR as usize {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let x = (state as f32 / u32::MAX as f32) * 2.0 - 1.0;
            let y = f.process(x);
            assert!(y.is_finite(), "filter produced non-finite output");
            assert!(y.abs() < 100.0, "filter unstable: {y}");
        }
    }
}
