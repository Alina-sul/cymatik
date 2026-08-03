//! The stage voice bank (Phase E): **each placed shape is a full [`Voice`]**,
//! gated by the loop playhead crossing the shape's time-span.
//!
//! The GUI turns the scene into a [`StageSnapshot`] — a fixed bank of
//! [`ShapeVoice`] entries, each a shape's [`VoiceParams`] plus the loop-time
//! span it occupies — and ships it over a `triple_buffer`. The audio-thread
//! [`StageVoices`] runs one real [`Voice`] per slot: when the sweeping playhead
//! enters a shape's span it fires a note-on (so the envelope opens), and a
//! note-off when it leaves. A shape's **length is thus its note duration**, its
//! **height its pitch**, and its whole voice (filter, envelope, delay, …) comes
//! from its params.
//!
//! Real-time safe: the voices (and their delay lines) are allocated once at
//! construction; the per-sample path only reads params and sums output.

use crate::dsp::config;
use crate::dsp::voice::{Voice, VoiceParams};

/// The frequency of pitch bin `bin`: [`config::STAGE_MIN_FREQ_HZ`] plus one
/// equal-tempered semitone per bin.
pub fn bin_freq(bin: usize) -> f32 {
    config::STAGE_MIN_FREQ_HZ * (bin as f32 / config::SEMITONES_PER_OCTAVE).exp2()
}

/// One shape's voice in the GUI→audio snapshot: its synth params plus the
/// loop-time span `[start, end)` (each in `[0, 1)`) the playhead gates it over.
#[derive(Clone, Copy)]
pub struct ShapeVoice {
    pub params: VoiceParams,
    pub start: f32,
    pub end: f32,
    /// False for empty slots (fewer shapes than the cap) or muted shapes.
    pub present: bool,
}

impl Default for ShapeVoice {
    fn default() -> Self {
        Self {
            params: VoiceParams::default(),
            start: 0.0,
            end: 0.0,
            present: false,
        }
    }
}

/// The full stage snapshot: a fixed bank of shape voices, GUI → audio.
#[derive(Clone, Copy)]
pub struct StageSnapshot {
    pub voices: [ShapeVoice; config::STAGE_MAX_VOICES],
}

impl Default for StageSnapshot {
    fn default() -> Self {
        Self {
            voices: [ShapeVoice::default(); config::STAGE_MAX_VOICES],
        }
    }
}

impl StageSnapshot {
    /// Whether any slot holds a (present, audible) shape.
    pub fn any_present(&self) -> bool {
        self.voices.iter().any(|v| v.present)
    }
}

/// The audio-thread bank: one [`Voice`] per slot, each gated by its shape's
/// time-span as the loop playhead sweeps.
pub struct StageVoices {
    voices: Vec<Voice>,
    /// Whether the playhead was inside slot `i`'s span last sample (for edges).
    inside: Vec<bool>,
    /// Loop position in `[0, 1)`.
    playhead: f32,
    inv_sample_rate: f32,
}

impl StageVoices {
    /// Creates the bank for the given sample rate. All voices (and their delay
    /// lines) allocate here, before the stream starts.
    pub fn new(sample_rate: f32) -> Self {
        let n = config::STAGE_MAX_VOICES;
        Self {
            voices: (0..n).map(|_| Voice::new(sample_rate)).collect(),
            inside: vec![false; n],
            playhead: 0.0,
            inv_sample_rate: 1.0 / sample_rate,
        }
    }

    /// The playhead position in `[0, 1)` across the loop.
    pub fn playhead(&self) -> f32 {
        self.playhead
    }

    /// Whether any voice is still producing sound (a note or a release tail).
    pub fn is_active(&self) -> bool {
        self.voices.iter().any(|v| v.is_active())
    }

    /// Refreshes every voice's params from the snapshot (pitch, waveform,
    /// filter, envelope, …). Call once per audio block, before the sample loop.
    pub fn set_params(&mut self, snap: &StageSnapshot) {
        for (v, s) in self.voices.iter_mut().zip(&snap.voices) {
            v.set_params(&s.params);
        }
    }

    /// Advances the playhead by `samples` without producing sound (the fast
    /// path when the stage is silent — keeps the visual sweep in time).
    pub fn advance_silent(&mut self, samples: usize, loop_secs: f32) {
        self.playhead = (self.playhead + self.step(loop_secs) * samples as f32).fract();
    }

    /// Renders one sample: advances the playhead, gates each present voice by
    /// its span (note-on entering, note-off leaving), and sums the output.
    pub fn tick(&mut self, snap: &StageSnapshot, loop_secs: f32) -> f32 {
        let p = self.playhead;
        self.playhead = (self.playhead + self.step(loop_secs)).fract();

        let mut out = 0.0;
        for (i, v) in self.voices.iter_mut().enumerate() {
            let s = &snap.voices[i];
            let inside = s.present && span_contains(s.start, s.end, p);
            if inside && !self.inside[i] {
                v.note_on();
            } else if !inside && self.inside[i] {
                v.note_off();
            }
            self.inside[i] = inside;
            // Process while gated or while a release/delay tail is still sounding.
            if inside || v.is_active() {
                out += v.process();
            }
        }
        out * config::STAGE_GAIN
    }

    /// The per-sample playhead increment for a sweep of `loop_secs`.
    fn step(&self, loop_secs: f32) -> f32 {
        self.inv_sample_rate / loop_secs.max(1e-3)
    }
}

/// Whether playhead `p` lies within the span `[start, end)`, wrapping around
/// the loop boundary when `start > end`.
fn span_contains(start: f32, end: f32, p: f32) -> bool {
    if start <= end {
        p >= start && p < end
    } else {
        p >= start || p < end
    }
}
