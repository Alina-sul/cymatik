//! Oscillator: a phase accumulator with four classic waveforms.
//!
//! Waveforms are computed directly from a normalized phase in `[0, 1)`. These
//! are the naive (non-band-limited) shapes — simple and exact at the
//! fundamental; anti-aliasing (e.g. PolyBLEP) is a later refinement.

/// The available oscillator waveforms. `Wavetable` is the drawn shape (Phase A):
/// its samples live outside the oscillator (in the params snapshot) and are read
/// via [`Osc::tick_wavetable`], not computed from phase.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Waveform {
    #[default]
    Sine,
    Triangle,
    Saw,
    Square,
    Wavetable,
}

impl Waveform {
    /// Maps a small integer to a waveform (for atomic/param transport).
    /// Out-of-range values fall back to `Sine`.
    pub const fn from_index(index: u8) -> Self {
        match index {
            1 => Waveform::Triangle,
            2 => Waveform::Saw,
            3 => Waveform::Square,
            4 => Waveform::Wavetable,
            _ => Waveform::Sine,
        }
    }

    /// The integer used by [`Waveform::from_index`].
    pub const fn to_index(self) -> u8 {
        match self {
            Waveform::Sine => 0,
            Waveform::Triangle => 1,
            Waveform::Saw => 2,
            Waveform::Square => 3,
            Waveform::Wavetable => 4,
        }
    }

    /// Evaluates the waveform at normalized phase `p` in `[0, 1)`.
    /// Output is in `[-1, 1]`. `Wavetable` has no closed form (returns 0); it is
    /// read from the drawn table by the caller.
    pub fn sample(self, p: f32) -> f32 {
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
            // The drawn shape has no closed form; it is read by `tick_wavetable`.
            Waveform::Wavetable => 0.0,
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
    pub fn tick(&mut self, freq_hz: f32, wave: Waveform) -> f32 {
        let out = wave.sample(self.phase);
        self.advance(freq_hz);
        out
    }

    /// Advances by one sample at `freq_hz` and returns `table` (one drawn cycle,
    /// values in `[-1, 1]`) sampled at the current phase with linear
    /// interpolation. The last sample interpolates back to the first, so a
    /// seamless table loops without a per-cycle click.
    pub fn tick_wavetable(&mut self, freq_hz: f32, table: &[f32]) -> f32 {
        let out = if table.is_empty() {
            0.0
        } else {
            let pos = self.phase * table.len() as f32;
            let i = pos as usize;
            let frac = pos - i as f32;
            let a = table[i % table.len()];
            let b = table[(i + 1) % table.len()];
            a + (b - a) * frac
        };
        self.advance(freq_hz);
        out
    }

    /// Advances the phase accumulator by one sample at `freq_hz`, wrapping at 1.
    fn advance(&mut self, freq_hz: f32) {
        self.phase += freq_hz * self.inv_sample_rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
    }
}
