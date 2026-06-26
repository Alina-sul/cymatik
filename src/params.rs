//! Lock-free transport of control parameters from the input thread to the
//! audio thread.
//!
//! Phase 1 uses a small bag of atomics shared via `Arc`. The audio callback only
//! ever *loads* these (no locks, no allocation), satisfying the real-time rule.
//! Phase 2 replaces this with a full `triple_buffer` snapshot once the GUI owns
//! the parameter set; the atomic approach keeps Phase 1 self-contained.

use crate::dsp::env::AdsrParams;
use crate::dsp::filter::FilterType;
use crate::dsp::osc::Waveform;
use crate::dsp::voice::VoiceParams;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

/// Envelope presets, cycled from the keyboard so the listener can hear
/// different envelope *shapes* without a full set of sliders (that arrives with
/// the GUI in Phase 2).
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

/// Atomics shared between the input thread (writer) and the audio thread
/// (reader). All accesses use `Relaxed` ordering — the values are independent
/// scalars and a slightly stale read is harmless for control parameters.
pub struct SharedParams {
    /// Bumped on every key-triggered note-on; the audio thread compares it
    /// against its own copy to detect a new note.
    trigger: AtomicU64,
    /// Frequency of the most recent note (Hz), stored as `f32` bits.
    note_hz: AtomicU32,
    waveform: AtomicU8,
    filter_type: AtomicU8,
    env_preset: AtomicU8,
    cutoff_hz: AtomicU32,
    resonance: AtomicU32,
    noise_level: AtomicU32,
}

impl Default for SharedParams {
    fn default() -> Self {
        Self {
            trigger: AtomicU64::new(0),
            note_hz: AtomicU32::new(440.0f32.to_bits()),
            waveform: AtomicU8::new(0),
            filter_type: AtomicU8::new(0),
            env_preset: AtomicU8::new(0),
            cutoff_hz: AtomicU32::new(12_000.0f32.to_bits()),
            resonance: AtomicU32::new(0.707f32.to_bits()),
            noise_level: AtomicU32::new(0.0f32.to_bits()),
        }
    }
}

impl SharedParams {
    /// Triggers a note at `freq_hz`: publishes the pitch, then bumps the trigger.
    pub fn trigger_note(&self, freq_hz: f32) {
        self.note_hz.store(freq_hz.to_bits(), Ordering::Relaxed);
        self.trigger.fetch_add(1, Ordering::Relaxed);
    }

    /// The current note-on counter (audio thread reads this to detect new notes).
    pub fn trigger(&self) -> u64 {
        self.trigger.load(Ordering::Relaxed)
    }

    /// The most recently published note frequency (Hz).
    pub fn note_hz(&self) -> f32 {
        f32::from_bits(self.note_hz.load(Ordering::Relaxed))
    }

    pub fn set_waveform(&self, w: Waveform) {
        self.waveform.store(w.to_index(), Ordering::Relaxed);
    }

    pub fn set_filter_type(&self, index: u8) {
        self.filter_type.store(index, Ordering::Relaxed);
    }

    pub fn set_env_preset(&self, index: u8) {
        self.env_preset
            .store(index % ENV_PRESETS.len() as u8, Ordering::Relaxed);
    }

    pub fn set_cutoff(&self, hz: f32) {
        self.cutoff_hz
            .store(hz.clamp(20.0, 18_000.0).to_bits(), Ordering::Relaxed);
    }

    pub fn cutoff(&self) -> f32 {
        f32::from_bits(self.cutoff_hz.load(Ordering::Relaxed))
    }

    pub fn set_resonance(&self, q: f32) {
        self.resonance
            .store(q.clamp(0.1, 25.0).to_bits(), Ordering::Relaxed);
    }

    pub fn resonance(&self) -> f32 {
        f32::from_bits(self.resonance.load(Ordering::Relaxed))
    }

    pub fn set_noise_level(&self, level: f32) {
        self.noise_level
            .store(level.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn noise_level(&self) -> f32 {
        f32::from_bits(self.noise_level.load(Ordering::Relaxed))
    }

    /// Builds a full [`VoiceParams`] snapshot from the current atomics. Called
    /// once per audio block (cheap; no allocation).
    pub fn snapshot(&self) -> VoiceParams {
        let preset = self.env_preset.load(Ordering::Relaxed) as usize;
        VoiceParams {
            waveform: Waveform::from_index(self.waveform.load(Ordering::Relaxed)),
            osc_level: 0.8,
            detune_cents: 0.0,
            noise_level: self.noise_level(),
            filter_type: FilterType::from_index(self.filter_type.load(Ordering::Relaxed)),
            cutoff_hz: self.cutoff(),
            resonance: self.resonance(),
            adsr: ENV_PRESETS[preset % ENV_PRESETS.len()].1,
            master: 0.8,
        }
    }
}
