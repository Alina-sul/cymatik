//! The stage voice (Phase B2): a rasterized shape grid played by a bank of
//! semitone oscillators.
//!
//! The GUI rasterizes the 3D scene into a [`StageGrid`] — amplitude and timbre
//! per (time column × pitch bin) cell, a spectrogram you sculpt — and ships it
//! over a `triple_buffer`. The [`StageBank`] scans the column under its
//! playhead each sample and sums one oscillator per active pitch bin, morphing
//! each between a pure sine and the drawn wavetable by the cell's timbre
//! (the Z axis of the stage).
//!
//! Everything here is real-time safe: fixed-size arrays, no allocation, no
//! locks. Per-bin amplitude/timbre are one-pole smoothed so cell edges (the
//! playhead crossing into a shape) don't click.

use crate::dsp::config;
use crate::dsp::filter::Biquad;
use crate::dsp::fx::{self, Delay};
use crate::dsp::osc::Waveform;
use crate::dsp::voice::VoiceParams;

/// One rasterized frame of the stage: per-cell amplitude, timbre, and waveform.
///
/// Indexed `[time_column][pitch_bin]`; bin 0 is the lowest pitch
/// ([`config::STAGE_MIN_FREQ_HZ`]), each bin one semitone up. `amp` is 0–1;
/// `timbre` is 0 (front of stage, pure sine) to 1 (back, the cell's `waveform`
/// fully expressed); `waveform` is a [`Waveform`] index — the "character"
/// endpoint the timbre morphs toward (default the drawn wavetable).
#[derive(Clone, Copy)]
pub struct StageGrid {
    pub amp: [[f32; config::STAGE_PITCH_BINS]; config::STAGE_TIME_STEPS],
    pub timbre: [[f32; config::STAGE_PITCH_BINS]; config::STAGE_TIME_STEPS],
    pub waveform: [[u8; config::STAGE_PITCH_BINS]; config::STAGE_TIME_STEPS],
}

impl Default for StageGrid {
    fn default() -> Self {
        Self {
            amp: [[0.0; config::STAGE_PITCH_BINS]; config::STAGE_TIME_STEPS],
            timbre: [[0.0; config::STAGE_PITCH_BINS]; config::STAGE_TIME_STEPS],
            // Empty cells are silent; the default character is the drawn
            // wavetable so a grid built with only amp/timbre morphs toward it.
            waveform: [[Waveform::Wavetable.to_index(); config::STAGE_PITCH_BINS];
                config::STAGE_TIME_STEPS],
        }
    }
}

impl StageGrid {
    /// Whether any cell has a non-zero amplitude.
    pub fn has_content(&self) -> bool {
        self.amp.iter().any(|col| col.iter().any(|&a| a > 0.0))
    }
}

/// The frequency of pitch bin `bin`: [`config::STAGE_MIN_FREQ_HZ`] plus one
/// equal-tempered semitone per bin.
pub fn bin_freq(bin: usize) -> f32 {
    config::STAGE_MIN_FREQ_HZ * (bin as f32 / config::SEMITONES_PER_OCTAVE).exp2()
}

/// Amplitude below which a bin is skipped entirely (fully faded out).
const BIN_SILENCE: f32 = 1e-4;

/// A bank of one oscillator per pitch bin, driven by the grid column under a
/// loop playhead the bank advances itself.
pub struct StageBank {
    inv_sample_rate: f32,
    /// One-pole coefficient for the per-bin amp/timbre smoothers.
    smooth_coeff: f32,
    /// Loop position in `[0, 1)` — the playhead across the grid's X axis.
    playhead: f32,
    /// Per-bin oscillator phase in `[0, 1)`.
    phases: [f32; config::STAGE_PITCH_BINS],
    /// Per-bin smoothed amplitude (toward the current cell's `amp`).
    amps: [f32; config::STAGE_PITCH_BINS],
    /// Per-bin smoothed timbre (toward the current cell's `timbre`).
    timbres: [f32; config::STAGE_PITCH_BINS],
    /// Per-bin frequency, precomputed at construction.
    freqs: [f32; config::STAGE_PITCH_BINS],
}

impl StageBank {
    /// Creates a bank for the given sample rate (Hz).
    pub fn new(sample_rate: f32) -> Self {
        let mut freqs = [0.0; config::STAGE_PITCH_BINS];
        for (bin, f) in freqs.iter_mut().enumerate() {
            *f = bin_freq(bin);
        }
        Self {
            inv_sample_rate: 1.0 / sample_rate,
            smooth_coeff: (-1.0 / (config::STAGE_SMOOTH_S * sample_rate)).exp(),
            playhead: 0.0,
            phases: [0.0; config::STAGE_PITCH_BINS],
            amps: [0.0; config::STAGE_PITCH_BINS],
            timbres: [0.0; config::STAGE_PITCH_BINS],
            freqs,
        }
    }

    /// The playhead position in `[0, 1)` across the loop.
    pub fn playhead(&self) -> f32 {
        self.playhead
    }

    /// Whether every bin has fully faded out (safe to skip processing).
    pub fn is_quiet(&self) -> bool {
        self.amps.iter().all(|&a| a < BIN_SILENCE)
    }

    /// Advances the playhead by `samples` without producing sound (the fast
    /// path when the stage is silent — the sweep keeps visual time).
    pub fn advance_silent(&mut self, samples: usize, loop_secs: f32) {
        let step = self.playhead_step(loop_secs) * samples as f32;
        self.playhead = (self.playhead + step).fract();
    }

    /// Renders one sample: advances the playhead, smooths every bin toward the
    /// current column, and sums the active oscillators. `wavetable` is the
    /// drawn cycle (the timbre morph target); `loop_secs` is the sweep period.
    pub fn tick(&mut self, grid: &StageGrid, loop_secs: f32, wavetable: &[f32]) -> f32 {
        let col = ((self.playhead * config::STAGE_TIME_STEPS as f32) as usize)
            .min(config::STAGE_TIME_STEPS - 1);
        self.playhead = (self.playhead + self.playhead_step(loop_secs)).fract();

        let mut out = 0.0;
        for bin in 0..config::STAGE_PITCH_BINS {
            let target = grid.amp[col][bin];
            // One-pole slew toward the cell's values (click-free cell edges).
            self.amps[bin] = target + (self.amps[bin] - target) * self.smooth_coeff;
            if self.amps[bin] < BIN_SILENCE {
                continue;
            }
            let t_target = grid.timbre[col][bin];
            self.timbres[bin] = t_target + (self.timbres[bin] - t_target) * self.smooth_coeff;

            let phase = self.phases[bin];
            self.phases[bin] = (phase + self.freqs[bin] * self.inv_sample_rate).fract();

            let sine = (phase * std::f32::consts::TAU).sin();
            let t = self.timbres[bin];
            // Morph sine → the cell's waveform ("character") by timbre. Skip the
            // character evaluation entirely at the front (t ≈ 0 → pure sine).
            let sample = if t > 0.0 {
                let character = match Waveform::from_index(grid.waveform[col][bin]) {
                    Waveform::Wavetable => read_wavetable(wavetable, phase),
                    wf => wf.sample(phase),
                };
                sine + (character - sine) * t
            } else {
                sine
            };
            out += self.amps[bin] * sample;
        }
        out * config::STAGE_GAIN
    }

    /// The per-sample playhead increment for a sweep of `loop_secs`.
    fn playhead_step(&self, loop_secs: f32) -> f32 {
        self.inv_sample_rate / loop_secs.max(1e-3)
    }
}

/// The modifier chain applied to the stage voice (Phase C): the synth's
/// post-source path — filter → drive → delay — driven by the *same*
/// [`VoiceParams`] the control panel edits, so the knobs color the shapes'
/// sound exactly as they color the live voice. (Envelope/keyboard stay
/// live-voice-only: a loop has no note gate.)
///
/// [`VoiceParams`]: crate::dsp::voice::VoiceParams
pub struct StageChain {
    filter: Biquad,
    delay: Delay,
}

impl StageChain {
    /// Creates the chain for the given sample rate (Hz). The delay line
    /// allocates here, before the stream starts — never in `process`.
    pub fn new(sample_rate: f32) -> Self {
        Self {
            filter: Biquad::new(sample_rate),
            delay: Delay::new(sample_rate),
        }
    }

    /// Refreshes the filter coefficients from the shared params. Call once per
    /// audio block, like `Voice::set_params`.
    pub fn set_params(&mut self, p: &VoiceParams) {
        self.filter.set(p.filter_type, p.cutoff_hz, p.resonance);
    }

    /// Processes one stage sample through filter → drive → delay.
    pub fn process(&mut self, x: f32, p: &VoiceParams) -> f32 {
        let filtered = self.filter.process(x);
        let driven = fx::drive(filtered, p.drive);
        self.delay
            .process(driven, p.delay_time, p.delay_feedback, p.delay_mix)
    }
}

/// Samples one drawn cycle at normalized `phase` with linear interpolation
/// (the same seamless-loop read as `Osc::tick_wavetable`).
fn read_wavetable(table: &[f32], phase: f32) -> f32 {
    if table.is_empty() {
        return 0.0;
    }
    let pos = phase * table.len() as f32;
    let i = pos as usize;
    let frac = pos - i as f32;
    let a = table[i % table.len()];
    let b = table[(i + 1) % table.len()];
    a + (b - a) * frac
}
