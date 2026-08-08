//! Biquad filter (RBJ cookbook) with low-pass / high-pass / band-pass modes.
//!
//! Coefficients follow Robert Bristow-Johnson's audio EQ cookbook. Processing
//! uses the Direct Form II Transposed structure, which is numerically friendly
//! and needs only two state words. Coefficients are recomputed when the filter
//! parameters change (cheaply, once per audio block) rather than per sample.

use crate::dsp::config;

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
        f.set(
            FilterType::Low,
            config::CUTOFF_MAX_HZ,
            config::DEFAULT_RESONANCE,
        );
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
        // Clamp to the musical floor and just under Nyquist (for stability).
        let nyquist = self.sample_rate * 0.5;
        let cutoff = cutoff_hz.clamp(config::CUTOFF_MIN_HZ, nyquist * 0.99);
        let q = q.clamp(config::RESONANCE_MIN, config::RESONANCE_MAX);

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

    /// The filter's magnitude response `|H|` at `freq_hz` — how much a pure
    /// sinusoid of that frequency is passed (1 = unchanged, <1 attenuated).
    /// Used to draw each harmonic partial at its filtered amplitude. Stateless.
    ///
    /// The caller must keep `freq_hz` below Nyquist: the response is periodic in
    /// the sample rate, so a frequency above it silently reports its *aliased*
    /// magnitude rather than rolling off.
    pub fn magnitude(&self, freq_hz: f32) -> f32 {
        let w = std::f32::consts::TAU * freq_hz / self.sample_rate;
        let (c1, s1) = (w.cos(), w.sin());
        let (c2, s2) = ((2.0 * w).cos(), (2.0 * w).sin());
        // Numerator/denominator of H(e^{jw}) at z^-1 = e^{-jw}.
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let num = (num_re * num_re + num_im * num_im).sqrt();
        let den = (den_re * den_re + den_im * den_im).sqrt();
        if den > 1e-9 { num / den } else { 0.0 }
    }
}
