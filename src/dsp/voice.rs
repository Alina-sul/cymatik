//! A single monophonic voice: oscillator + noise → filter → ADSR amplitude.
//!
//! The voice owns its DSP primitives and renders one sample at a time. Control
//! parameters arrive as a plain [`VoiceParams`] snapshot via [`Voice::set_params`]
//! (called once per audio block, where the filter coefficients are refreshed);
//! `process` then runs per sample. Nothing here allocates or locks, so it is
//! safe to call from the real-time audio callback.

use crate::dsp::config;
use crate::dsp::env::{Adsr, AdsrParams};
use crate::dsp::filter::{Biquad, FilterType};
use crate::dsp::noise::Noise;
use crate::dsp::osc::{Osc, Waveform};
use crate::dsp::pitch::cents_to_ratio;

/// A full snapshot of the voice's control parameters.
#[derive(Clone, Copy, Debug)]
pub struct VoiceParams {
    pub waveform: Waveform,
    pub osc_level: f32,
    /// Oscillator detune in cents, applied on top of the played note.
    pub detune_cents: f32,
    pub noise_level: f32,
    pub filter_type: FilterType,
    pub cutoff_hz: f32,
    pub resonance: f32,
    pub adsr: AdsrParams,
    pub master: f32,
}

impl Default for VoiceParams {
    fn default() -> Self {
        Self {
            waveform: Waveform::Sine,
            osc_level: config::DEFAULT_OSC_LEVEL,
            detune_cents: config::DEFAULT_DETUNE_CENTS,
            noise_level: config::DEFAULT_NOISE_LEVEL,
            filter_type: FilterType::Low,
            cutoff_hz: config::DEFAULT_CUTOFF_HZ,
            resonance: config::DEFAULT_RESONANCE,
            adsr: AdsrParams::default(),
            master: config::DEFAULT_MASTER,
        }
    }
}

/// One monophonic synthesizer voice.
pub struct Voice {
    osc: Osc,
    noise: Noise,
    env: Adsr,
    filter: Biquad,
    params: VoiceParams,
    /// Frequency of the currently/last played note (Hz).
    note_hz: f32,
}

impl Voice {
    /// Creates a voice for the given sample rate (Hz).
    pub fn new(sample_rate: f32) -> Self {
        Self {
            osc: Osc::new(sample_rate),
            noise: Noise::new(0x2545_f491),
            env: Adsr::new(sample_rate),
            filter: Biquad::new(sample_rate),
            params: VoiceParams::default(),
            note_hz: 440.0,
        }
    }

    /// Updates the control snapshot and refreshes filter coefficients. Call once
    /// per audio block before the per-sample `process` loop.
    pub fn set_params(&mut self, params: &VoiceParams) {
        self.params = *params;
        self.filter
            .set(params.filter_type, params.cutoff_hz, params.resonance);
    }

    /// Starts a note at `freq_hz`, retriggering the envelope and clearing the
    /// filter state for a clean attack.
    pub fn note_on(&mut self, freq_hz: f32) {
        self.note_hz = freq_hz;
        self.osc.reset();
        self.filter.reset();
        self.env.note_on();
    }

    /// Releases the current note (enters the envelope's release stage).
    pub fn note_off(&mut self) {
        self.env.note_off(&self.params.adsr);
    }

    /// True while the voice is still producing sound.
    pub fn is_active(&self) -> bool {
        self.env.is_active()
    }

    /// Renders the next output sample.
    pub fn process(&mut self) -> f32 {
        let p = &self.params;

        // Detune the played note by the configured cents.
        let freq = self.note_hz * cents_to_ratio(p.detune_cents);

        let osc = self.osc.tick(freq, p.waveform) * p.osc_level;
        let noise = self.noise.tick() * p.noise_level;
        let mixed = osc + noise;

        let filtered = self.filter.process(mixed);
        let gain = self.env.tick(&p.adsr);

        filtered * gain * p.master
    }
}
