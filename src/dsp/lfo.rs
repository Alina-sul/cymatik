//! Low-frequency oscillator for modulation.
//!
//! A slow sine (well below audio rate) whose output in `[-1, 1]` is routed to a
//! target — pitch, filter cutoff, or amplitude (tremolo). It's the same phase
//! accumulator idea as the audio oscillator, just running at a few Hz.
//!
//! [`LfoTarget::modulation`] is the single definition of what each target
//! *means*, shared by the audio voice and by the 3D forms that draw themselves
//! modulating, so the two can't drift apart.

use crate::dsp::config;

/// What one LFO sample does to a voice: multipliers to apply at the pitch, the
/// filter, and the amplitude stage. Untargeted stages get `1.0`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LfoMod {
    /// Multiplies the oscillator frequency (±[`config::LFO_PITCH_SEMITONES`]).
    pub pitch_ratio: f32,
    /// Multiplies the filter cutoff (±[`config::LFO_FILTER_OCTAVES`]).
    pub cutoff_ratio: f32,
    /// Scales the amplitude. Tremolo only ever *dips*, between `1 - depth`
    /// and `1` — it never boosts above the resting level.
    pub amp_scale: f32,
}

impl LfoMod {
    /// No modulation: every stage passes through unchanged.
    pub const NONE: Self = Self {
        pitch_ratio: 1.0,
        cutoff_ratio: 1.0,
        amp_scale: 1.0,
    };
}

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

    /// What one LFO sample (`lfo` in `[-1, 1]`, scaled by `depth`) does to a
    /// voice. The audio path and the drawn 3D form both route through here, so
    /// a shape animates by exactly the amount it is modulated by.
    pub fn modulation(self, lfo: f32, depth: f32) -> LfoMod {
        match self {
            LfoTarget::Off => LfoMod::NONE,
            LfoTarget::Pitch => {
                let semis = lfo * depth * config::LFO_PITCH_SEMITONES;
                LfoMod {
                    pitch_ratio: 2.0f32.powf(semis / config::SEMITONES_PER_OCTAVE),
                    ..LfoMod::NONE
                }
            }
            LfoTarget::Filter => LfoMod {
                cutoff_ratio: 2.0f32.powf(lfo * depth * config::LFO_FILTER_OCTAVES),
                ..LfoMod::NONE
            },
            LfoTarget::Amp => LfoMod {
                amp_scale: 1.0 - depth * 0.5 * (1.0 - lfo),
                ..LfoMod::NONE
            },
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
