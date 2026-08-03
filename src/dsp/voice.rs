//! A single monophonic voice: oscillator + noise → filter → drive → ADSR →
//! tremolo → master → delay, with an LFO routable to pitch, filter, or amplitude.
//!
//! The voice owns its DSP primitives and renders one sample at a time. Control
//! parameters arrive as a plain [`VoiceParams`] snapshot via [`Voice::set_params`]
//! (called once per audio block, where the base filter coefficients are
//! refreshed); `process` then runs per sample. Amplitude-domain params are
//! smoothed per sample to avoid clicks. Nothing here allocates or locks in the
//! per-sample path, so it is safe to call from the real-time audio callback.

use crate::dsp::config;
use crate::dsp::env::{Adsr, AdsrParams};
use crate::dsp::filter::{Biquad, FilterType};
use crate::dsp::fx::{self, Delay};
use crate::dsp::lfo::{Lfo, LfoTarget};
use crate::dsp::noise::Noise;
use crate::dsp::osc::{Osc, Waveform};
use crate::dsp::pitch::cents_to_ratio;
use crate::dsp::smooth::Smoother;

/// A full snapshot of the voice's control parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceParams {
    pub waveform: Waveform,
    /// One drawn cycle (values in `[-1, 1]`), read when `waveform` is
    /// [`Waveform::Wavetable`]. Defaults to a sine so the drawn source is
    /// audible before anything is sketched.
    pub wavetable: [f32; config::WAVETABLE_LEN],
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
    /// Waveshaper drive amount (0 = clean).
    pub drive: f32,
    pub delay_time: f32,
    pub delay_feedback: f32,
    pub delay_mix: f32,
    pub lfo_target: LfoTarget,
    pub lfo_rate: f32,
    pub lfo_depth: f32,
    pub master: f32,
}

/// Builds a one-cycle sine wavetable — the default drawn shape.
fn default_wavetable() -> [f32; config::WAVETABLE_LEN] {
    let mut table = [0.0; config::WAVETABLE_LEN];
    for (i, s) in table.iter_mut().enumerate() {
        let phase = i as f32 / config::WAVETABLE_LEN as f32;
        *s = (phase * std::f32::consts::TAU).sin();
    }
    table
}

impl Default for VoiceParams {
    fn default() -> Self {
        Self {
            waveform: Waveform::Sine,
            wavetable: default_wavetable(),
            freq_hz: config::DEFAULT_FREQ_HZ,
            osc_level: config::DEFAULT_OSC_LEVEL,
            detune_cents: config::DEFAULT_DETUNE_CENTS,
            noise_level: config::DEFAULT_NOISE_LEVEL,
            filter_type: FilterType::Low,
            cutoff_hz: config::DEFAULT_CUTOFF_HZ,
            resonance: config::DEFAULT_RESONANCE,
            adsr: AdsrParams::default(),
            drive: config::DEFAULT_DRIVE,
            delay_time: config::DEFAULT_DELAY_TIME_S,
            delay_feedback: config::DEFAULT_DELAY_FEEDBACK,
            delay_mix: config::DEFAULT_DELAY_MIX,
            lfo_target: LfoTarget::Off,
            lfo_rate: config::DEFAULT_LFO_RATE_HZ,
            lfo_depth: config::DEFAULT_LFO_DEPTH,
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
    lfo: Lfo,
    delay: Delay,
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
            lfo: Lfo::new(sample_rate),
            delay: Delay::new(sample_rate),
            params: VoiceParams::default(),
            osc_level: Smoother::new(sample_rate, t, config::DEFAULT_OSC_LEVEL),
            noise_level: Smoother::new(sample_rate, t, config::DEFAULT_NOISE_LEVEL),
            master: Smoother::new(sample_rate, t, config::DEFAULT_MASTER),
        }
    }

    /// Updates the control snapshot and refreshes the base filter coefficients.
    /// Call once per audio block before the per-sample `process` loop. When the
    /// LFO targets the filter, `process` re-sets the coefficients per sample.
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

    /// True while the voice's envelope is producing sound. (A delay tail can
    /// outlast this; the audio thread keeps processing while the delay is wet.)
    pub fn is_active(&self) -> bool {
        self.env.is_active()
    }

    /// Renders the next output sample.
    pub fn process(&mut self) -> f32 {
        // Borrow rather than copy: `VoiceParams` now carries the wavetable, and
        // copying it every sample would be needless work in the RT callback.
        let p = &self.params;

        // One LFO sample, shared by whichever routing is active.
        let lfo = if p.lfo_target == LfoTarget::Off {
            0.0
        } else {
            self.lfo.tick(p.lfo_rate)
        };

        // Pitch: shift by up to ±LFO_PITCH_SEMITONES at full depth.
        let pitch_ratio = if p.lfo_target == LfoTarget::Pitch {
            let semis = lfo * p.lfo_depth * config::LFO_PITCH_SEMITONES;
            2.0f32.powf(semis / config::SEMITONES_PER_OCTAVE)
        } else {
            1.0
        };
        let freq = p.freq_hz * cents_to_ratio(p.detune_cents) * pitch_ratio;

        let osc_raw = if p.waveform == Waveform::Wavetable {
            self.osc.tick_wavetable(freq, &p.wavetable)
        } else {
            self.osc.tick(freq, p.waveform)
        };
        let osc = osc_raw * self.osc_level.tick(p.osc_level);
        let noise = self.noise.tick() * self.noise_level.tick(p.noise_level);
        let mixed = osc + noise;

        // Cutoff modulation (in octaves): the LFO, when routed to the filter.
        // Recompute the coefficients this sample only while it contributes;
        // otherwise the block coefficients from `set_params` hold.
        if p.lfo_target == LfoTarget::Filter {
            let cutoff = p.cutoff_hz * 2.0f32.powf(lfo * p.lfo_depth * config::LFO_FILTER_OCTAVES);
            self.filter.set(p.filter_type, cutoff, p.resonance);
        }
        let filtered = self.filter.process(mixed);

        let driven = fx::drive(filtered, p.drive);
        let enveloped = driven * self.env.tick(&p.adsr);

        // Tremolo: amplitude dips between (1 - depth) and 1.
        let trem = if p.lfo_target == LfoTarget::Amp {
            1.0 - p.lfo_depth * 0.5 * (1.0 - lfo)
        } else {
            1.0
        };

        let out = enveloped * trem * self.master.tick(p.master);
        self.delay
            .process(out, p.delay_time, p.delay_feedback, p.delay_mix)
    }
}
