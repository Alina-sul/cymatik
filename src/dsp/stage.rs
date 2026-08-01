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

/// One rasterized frame of the stage: per-cell amplitude and timbre.
///
/// Indexed `[time_column][pitch_bin]`; bin 0 is the lowest pitch
/// ([`config::STAGE_MIN_FREQ_HZ`]), each bin one semitone up. `amp` is 0–1;
/// `timbre` is 0 (front of stage, pure sine) to 1 (back, the drawn wavetable).
#[derive(Clone, Copy)]
pub struct StageGrid {
    pub amp: [[f32; config::STAGE_PITCH_BINS]; config::STAGE_TIME_STEPS],
    pub timbre: [[f32; config::STAGE_PITCH_BINS]; config::STAGE_TIME_STEPS],
}

impl Default for StageGrid {
    fn default() -> Self {
        Self {
            amp: [[0.0; config::STAGE_PITCH_BINS]; config::STAGE_TIME_STEPS],
            timbre: [[0.0; config::STAGE_PITCH_BINS]; config::STAGE_TIME_STEPS],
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
            // Blend only when the wavetable actually contributes.
            let sample = if t > 0.0 {
                sine + (read_wavetable(wavetable, phase) - sine) * t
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
