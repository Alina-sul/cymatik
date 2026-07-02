//! A single monophonic voice: oscillator + noise → filter → ADSR amplitude.
//!
//! The voice owns its DSP primitives and renders one sample at a time. Control
//! parameters arrive as a plain [`VoiceParams`] snapshot via [`Voice::set_params`]
//! (called once per audio block, where the filter coefficients are refreshed);
//! `process` then runs per sample. Amplitude-domain params are smoothed per
//! sample to avoid clicks. Nothing here allocates or locks, so it is safe to
//! call from the real-time audio callback.

use crate::dsp::config;
use crate::dsp::env::{Adsr, AdsrParams};
use crate::dsp::filter::{Biquad, FilterType};
use crate::dsp::noise::Noise;
use crate::dsp::osc::{Osc, Waveform};
use crate::dsp::pitch::cents_to_ratio;
use crate::dsp::smooth::Smoother;

/// A full snapshot of the voice's control parameters.
#[derive(Clone, Copy, Debug)]
pub struct VoiceParams {
    pub waveform: Waveform,
    /// Oscillator / play frequency in Hz (the keyboard overrides this while a
    /// note is held; the slider drives it otherwise).
    pub freq_hz: f32,
    pub osc_level: f32,
    /// Oscillator detune in cents, applied on top of `freq_hz`.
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
            freq_hz: config::DEFAULT_FREQ_HZ,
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
    // Per-sample smoothers for the click-prone amplitude params.
    osc_level: Smoother,
    noise_level: Smoother,
    master: Smoother,
}

impl Voice {
    /// Creates a voice for the given sample rate (Hz).
    pub fn new(sample_rate: f32) -> Self {
        let t = config::SMOOTH_TIME_S;
        Self {
            osc: Osc::new(sample_rate),
            noise: Noise::new(0x2545_f491),
            env: Adsr::new(sample_rate),
            filter: Biquad::new(sample_rate),
            params: VoiceParams::default(),
            osc_level: Smoother::new(sample_rate, t, config::DEFAULT_OSC_LEVEL),
            noise_level: Smoother::new(sample_rate, t, config::DEFAULT_NOISE_LEVEL),
            master: Smoother::new(sample_rate, t, config::DEFAULT_MASTER),
        }
    }

    /// Updates the control snapshot and refreshes filter coefficients. Call once
    /// per audio block before the per-sample `process` loop.
    pub fn set_params(&mut self, params: &VoiceParams) {
        self.params = *params;
        self.filter
            .set(params.filter_type, params.cutoff_hz, params.resonance);
    }

    /// Starts a note by retriggering the envelope from its current level. Pitch
    /// comes from `params.freq_hz`. The oscillator phase and filter state are
    /// intentionally *not* reset: zeroing them mid-signal causes a click on a
    /// legato retrigger, and the attack ramp already shapes the transient.
    pub fn note_on(&mut self) {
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

        // Detune the play frequency by the configured cents.
        let freq = p.freq_hz * cents_to_ratio(p.detune_cents);

        let osc = self.osc.tick(freq, p.waveform) * self.osc_level.tick(p.osc_level);
        let noise = self.noise.tick() * self.noise_level.tick(p.noise_level);
        let mixed = osc + noise;

        let filtered = self.filter.process(mixed);
        let gain = self.env.tick(&p.adsr);

        filtered * gain * self.master.tick(p.master)
    }
}
