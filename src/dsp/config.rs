//! Base sound configuration — central, tweakable constants.
//!
//! This is the one place to reshape the default voice and the parameter ranges
//! without hunting through the DSP. The `DEFAULT_*` values seed `VoiceParams`,
//! `AdsrParams`, and `SharedParams`; the `*_MIN`/`*_MAX` values clamp user
//! input. Everything is `pub` so it reads as `config::NAME` from anywhere.
//!
//! Play with these freely — they only affect defaults and limits, not the DSP
//! algorithms themselves.

use crate::dsp::env::AdsrParams;

// --- Oscillator ---

/// Default oscillator / play frequency (Hz).
pub const DEFAULT_FREQ_HZ: f32 = 220.0;

/// Oscillator frequency range (Hz), log-scaled in the UI.
pub const FREQ_MIN_HZ: f32 = 20.0;
pub const FREQ_MAX_HZ: f32 = 2_000.0;

/// Default oscillator level (0–1).
pub const DEFAULT_OSC_LEVEL: f32 = 0.8;

/// Default detune applied to the oscillator (cents).
pub const DEFAULT_DETUNE_CENTS: f32 = 0.0;

/// Detune range (cents).
pub const DETUNE_MIN_CENTS: f32 = -50.0;
pub const DETUNE_MAX_CENTS: f32 = 50.0;

/// Generic level range (0–1) for osc/noise/master sliders.
pub const LEVEL_MIN: f32 = 0.0;
pub const LEVEL_MAX: f32 = 1.0;

// --- Wavetable (drawn 2D waveform) ---

/// Length of the drawn wavetable — one cycle, in samples. The oscillator reads
/// it with linear interpolation, so this is a drawing-resolution choice rather
/// than an aliasing-critical one; a power of two keeps the phase math tidy.
pub const WAVETABLE_LEN: usize = 512;

// --- Noise ---

/// Default white-noise level (0–1). Uses the generic `LEVEL_MIN`/`LEVEL_MAX`
/// range like the other level sliders.
pub const DEFAULT_NOISE_LEVEL: f32 = 0.0;

// --- Filter ---

/// Default filter cutoff (Hz).
pub const DEFAULT_CUTOFF_HZ: f32 = 12_000.0;

/// Default filter resonance / Q.
pub const DEFAULT_RESONANCE: f32 = 0.707;

/// Musical cutoff range (Hz). The filter additionally clamps to just under
/// Nyquist for stability, so this need not know the sample rate.
pub const CUTOFF_MIN_HZ: f32 = 20.0;
pub const CUTOFF_MAX_HZ: f32 = 18_000.0;

/// Resonance / Q range.
pub const RESONANCE_MIN: f32 = 0.1;
pub const RESONANCE_MAX: f32 = 25.0;

// --- Envelope (default ADSR) ---

pub const DEFAULT_ATTACK_S: f32 = 0.01;
pub const DEFAULT_DECAY_S: f32 = 0.1;
pub const DEFAULT_SUSTAIN: f32 = 0.7;
pub const DEFAULT_RELEASE_S: f32 = 0.3;

/// Envelope slider maxima (the minimum is always 0).
pub const ATTACK_MAX_S: f32 = 2.0;
pub const DECAY_MAX_S: f32 = 2.0;
pub const RELEASE_MAX_S: f32 = 3.0;

// --- Drive (waveshaper) ---

/// Default drive amount (0 = clean).
pub const DEFAULT_DRIVE: f32 = 0.0;

/// Pre-gain into the waveshaper at full drive (amount = 1). Higher = more
/// distortion/harmonics.
pub const DRIVE_MAX_GAIN: f32 = 24.0;

// --- Delay ---

/// Delay defaults.
pub const DEFAULT_DELAY_TIME_S: f32 = 0.25;
pub const DEFAULT_DELAY_FEEDBACK: f32 = 0.3;
pub const DEFAULT_DELAY_MIX: f32 = 0.0;

/// Delay parameter ranges.
pub const DELAY_TIME_MIN_S: f32 = 0.0;
pub const DELAY_TIME_MAX_S: f32 = 1.0;
pub const DELAY_FEEDBACK_MAX: f32 = 0.9;

// --- LFO ---

/// Default LFO settings (off by default).
pub const DEFAULT_LFO_RATE_HZ: f32 = 5.0;
pub const DEFAULT_LFO_DEPTH: f32 = 0.5;

/// LFO rate range (Hz), log-scaled in the UI.
pub const LFO_RATE_MIN_HZ: f32 = 0.1;
pub const LFO_RATE_MAX_HZ: f32 = 20.0;

/// Modulation spans at full depth: pitch (semitones), filter cutoff (octaves).
pub const LFO_PITCH_SEMITONES: f32 = 2.0;
pub const LFO_FILTER_OCTAVES: f32 = 2.0;

// --- Looper ---

/// Number of loop channels.
pub const LOOPER_SLOTS: usize = 4;

/// Maximum length of one loop (seconds); buffers are sized for this.
pub const LOOP_MAX_SECONDS: f32 = 12.0;

/// Default per-loop playback volume (0–1).
pub const DEFAULT_LOOP_VOLUME: f32 = 0.8;

// --- Color map ---

/// OKLCh lightness / chroma for the default pitch-class hue wheel.
pub const COLORMAP_DEFAULT_LIGHTNESS: f32 = 0.72;
pub const COLORMAP_DEFAULT_CHROMA: f32 = 0.13;

// --- Stage (3D shapes → sound, Phase E: each shape is a Voice) ---

/// Maximum simultaneous stage voices — one per placed shape (bounded polyphony).
pub const STAGE_MAX_VOICES: usize = 16;

/// Pitch resolution: one bin per semitone up the Y axis.
pub const STAGE_PITCH_BINS: usize = 48;

/// Frequency of the lowest pitch bin (Hz). C2; with 48 semitone bins the
/// stage spans four octaves, C2–B5.
pub const STAGE_MIN_FREQ_HZ: f32 = 65.406;

/// MIDI note of the lowest pitch bin (C2), for placing played notes as shapes.
pub const STAGE_MIN_MIDI: u8 = 36;

/// Default stage output level (0–1) and its UI range (shared `LEVEL_*`).
pub const DEFAULT_STAGE_LEVEL: f32 = 0.6;

/// Default loop length: seconds for one playhead sweep across X.
pub const DEFAULT_STAGE_LOOP_S: f32 = 2.0;

/// Loop-length range (seconds).
pub const STAGE_LOOP_MIN_S: f32 = 0.5;
pub const STAGE_LOOP_MAX_S: f32 = 8.0;

/// Fixed gain applied to the summed voice bank so a handful of full-level
/// voices lands well below clipping (headroom for chords/clusters).
pub const STAGE_GAIN: f32 = 0.25;

// --- Form families ---

/// Base weight of a sphere's overtones (harmonics above the fundamental).
/// Low so an orb stays a pure, round tone even at full roughness; box and
/// pyramid weights are structural (odd-only / all) and need no constant.
pub const SPHERE_OVERTONE_WEIGHT: f32 = 0.3;

/// How strongly a sculpted bump's harmonic content feeds the wavetable: the
/// gain from `sculpt_partials` magnitudes to added partial amplitudes (each
/// capped at 1 so the fundamental still leads).
pub const SCULPT_HARMONIC_GAIN: f32 = 1.5;

// --- Master ---

/// Default master output level (0–1).
pub const DEFAULT_MASTER: f32 = 0.8;

// --- Smoothing ---

/// One-pole smoothing time for click-free amplitude changes (seconds).
pub const SMOOTH_TIME_S: f32 = 0.01;

// --- Analysis / display ---

/// FFT window size for the spectrum and feature extraction. Power of two.
pub const FFT_SIZE: usize = 2048;

/// Number of most-recent samples the oscilloscope draws.
pub const SCOPE_LEN: usize = 1024;

/// Capacity of the audio→GUI sample ring buffer. Sized well above one GUI
/// frame's worth of samples so the GUI can drain in bursts without overrun.
pub const SAMPLE_RING_CAPACITY: usize = 8192;

/// Floor for dB readouts and the spectrum display; quieter values clamp here.
pub const DB_FLOOR: f32 = -100.0;

/// Below this RMS level (dBFS) the analysis treats the input as silent: it skips
/// the FFT and freezes the frequency/centroid readouts, which would otherwise
/// jitter meaninglessly on near-silent (denormal / decaying) residue.
pub const ANALYSIS_SILENCE_DB: f32 = -70.0;

// --- Pitch ---

/// Reference pitch: MIDI note [`A4_MIDI`] is tuned to [`A4_HZ`].
pub const A4_HZ: f32 = 440.0;
pub const A4_MIDI: u8 = 69;

/// Cents in one octave (used for detune ↔ frequency-ratio conversion).
pub const CENTS_PER_OCTAVE: f32 = 1200.0;

/// Semitones in one octave.
pub const SEMITONES_PER_OCTAVE: f32 = 12.0;

// --- Envelope presets ---

/// Named ADSR presets, cycled from the keyboard so different envelope *shapes*
/// can be heard without a full set of sliders (those arrive with the GUI in
/// Phase 2). Add or tweak entries freely.
pub const ENV_PRESETS: [(&str, AdsrParams); 4] = [
    (
        "pluck",
        AdsrParams {
            attack: 0.002,
            decay: 0.12,
            sustain: 0.0,
            release: 0.12,
        },
    ),
    (
        "pad",
        AdsrParams {
            attack: 0.2,
            decay: 0.1,
            sustain: 0.8,
            release: 0.5,
        },
    ),
    (
        "stab",
        AdsrParams {
            attack: 0.005,
            decay: 0.05,
            sustain: 0.4,
            release: 0.08,
        },
    ),
    (
        "swell",
        AdsrParams {
            attack: 0.5,
            decay: 0.2,
            sustain: 0.7,
            release: 0.8,
        },
    ),
];
