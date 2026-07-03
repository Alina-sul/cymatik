//! Low-frequency oscillator for modulation.
//!
//! A slow sine (well below audio rate) whose output in `[-1, 1]` is routed to a
//! target — pitch, filter cutoff, or amplitude (tremolo). It's the same phase
//! accumulator idea as the audio oscillator, just running at a few Hz.

/// What the LFO modulates.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LfoTarget {
    #[default]
    Off,
    Pitch,
    Filter,
    Amp,
}

impl LfoTarget {
    /// Maps a small integer to a target (for the UI selector). Out-of-range
    /// values fall back to `Off`.
    pub fn from_index(index: u8) -> Self {
        match index {
            1 => LfoTarget::Pitch,
            2 => LfoTarget::Filter,
            3 => LfoTarget::Amp,
            _ => LfoTarget::Off,
        }
    }
}

/// A sine LFO carrying its own phase.
pub struct Lfo {
    phase: f32,
    inv_sample_rate: f32,
}

impl Lfo {
    /// Creates an LFO for the given sample rate (Hz).
    pub fn new(sample_rate: f32) -> Self {
        Self {
            phase: 0.0,
            inv_sample_rate: 1.0 / sample_rate,
        }
    }

    /// Advances one sample at `rate_hz` and returns the LFO value in `[-1, 1]`.
    pub fn tick(&mut self, rate_hz: f32) -> f32 {
        let out = (self.phase * std::f32::consts::TAU).sin();
        self.phase += rate_hz * self.inv_sample_rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        out
    }
}
