//! Oscillator: a phase accumulator with four classic waveforms.
//!
//! Waveforms are computed directly from a normalized phase in `[0, 1)`. These
//! are the naive (non-band-limited) shapes — simple and exact at the
//! fundamental; anti-aliasing (e.g. PolyBLEP) is a later refinement.

/// The available oscillator waveforms.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Waveform {
    #[default]
    Sine,
    Triangle,
    Saw,
    Square,
}

impl Waveform {
    /// Maps a small integer to a waveform (for atomic/param transport).
    /// Out-of-range values fall back to `Sine`.
    pub fn from_index(index: u8) -> Self {
        match index {
            1 => Waveform::Triangle,
            2 => Waveform::Saw,
            3 => Waveform::Square,
            _ => Waveform::Sine,
        }
    }

    /// The integer used by [`Waveform::from_index`].
    pub fn to_index(self) -> u8 {
        match self {
            Waveform::Sine => 0,
            Waveform::Triangle => 1,
            Waveform::Saw => 2,
            Waveform::Square => 3,
        }
    }

    /// Evaluates the waveform at normalized phase `p` in `[0, 1)`.
    /// Output is in `[-1, 1]`.
    fn sample(self, p: f32) -> f32 {
        match self {
            Waveform::Sine => (p * std::f32::consts::TAU).sin(),
            // Triangle: peaks at +1 (p=0.5), troughs at -1 (p=0 and p=1).
            Waveform::Triangle => 1.0 - 4.0 * (p - 0.5).abs(),
            Waveform::Saw => 2.0 * p - 1.0,
            Waveform::Square => {
                if p < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
        }
    }
}

/// A single oscillator carrying its own phase.
pub struct Osc {
    /// Normalized phase in `[0, 1)`.
    phase: f32,
    /// Cached `1 / sample_rate`, to turn Hz into phase increment per sample.
    inv_sample_rate: f32,
}

impl Osc {
    /// Creates an oscillator for the given sample rate (Hz).
    pub fn new(sample_rate: f32) -> Self {
        Self {
            phase: 0.0,
            inv_sample_rate: 1.0 / sample_rate,
        }
    }

    /// Resets the phase to zero (e.g. on note-on for a consistent attack).
    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Advances the oscillator by one sample at `freq_hz` and returns the
    /// `wave` output in `[-1, 1]`.
    pub fn next(&mut self, freq_hz: f32, wave: Waveform) -> f32 {
        let out = wave.sample(self.phase);
        self.phase += freq_hz * self.inv_sample_rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    #[test]
    fn index_roundtrips() {
        for w in [
            Waveform::Sine,
            Waveform::Triangle,
            Waveform::Saw,
            Waveform::Square,
        ] {
            assert_eq!(Waveform::from_index(w.to_index()), w);
        }
        // Out-of-range falls back to Sine.
        assert_eq!(Waveform::from_index(99), Waveform::Sine);
    }

    #[test]
    fn output_stays_in_range() {
        for wave in [
            Waveform::Sine,
            Waveform::Triangle,
            Waveform::Saw,
            Waveform::Square,
        ] {
            let mut osc = Osc::new(SR);
            for _ in 0..SR as usize {
                let s = osc.next(440.0, wave);
                assert!((-1.0..=1.0).contains(&s), "{wave:?} produced {s}");
            }
        }
    }

    #[test]
    fn square_is_bipolar() {
        // 100 Hz → 480-sample period at this rate. Sample well inside each half
        // (away from the 0.5 boundary) so f32 phase drift can't flip the sign.
        let mut osc = Osc::new(SR);
        // First sample sits in the first half → +1.
        assert_eq!(osc.next(100.0, Waveform::Square), 1.0);
        // Advance ~70% into the period → second half → -1.
        for _ in 0..(480 * 7 / 10 - 1) {
            osc.next(100.0, Waveform::Square);
        }
        assert_eq!(osc.next(100.0, Waveform::Square), -1.0);
    }

    #[test]
    fn phase_wraps_and_period_matches_frequency() {
        // A 100 Hz saw advanced exactly one period (480 samples) returns near
        // its start. Few accumulations keep f32 drift negligible.
        let mut osc = Osc::new(SR);
        let start = osc.next(100.0, Waveform::Saw);
        for _ in 0..(480 - 1) {
            osc.next(100.0, Waveform::Saw);
        }
        let after_one_period = osc.next(100.0, Waveform::Saw);
        assert!((after_one_period - start).abs() < 1e-3);
    }
}
