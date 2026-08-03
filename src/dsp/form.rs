//! Form → sound: a shape's outline generates its waveform.
//!
//! Phase E's through-line is *the shape is the sound*. `roughness` (0…1) is the
//! smooth↔jagged control: it shapes one cycle of the wave — a **round, smooth**
//! form (0) sounds as a pure sine; a **jagged, spiky** form (1) grows harmonics
//! toward a bright saw. The same table drives both the oscillator (the tone)
//! and the shape's on-stage silhouette (its look), so form and sound can't
//! disagree.

use crate::dsp::config;
use crate::dsp::filter::Biquad;
use crate::dsp::fx;
use crate::dsp::osc::Osc;
use crate::dsp::voice::VoiceParams;

/// Harmonics summed to build the wave; enough for an audibly bright top.
const HARMONICS: usize = 16;

/// Renders one steady-state cycle of a voice's **tone** — its wavetable read at
/// `freq_hz` and run through the same filter and drive the audio thread uses —
/// so the drawn form matches the *heard* timbre, not the raw oscillator wave.
/// Amplitude is left natural (a closed filter really does shrink it); the
/// caller clamps for display. Envelope/LFO are time-domain and not applied.
pub fn render_tone_cycle(
    voice: &VoiceParams,
    freq_hz: f32,
    sample_rate: f32,
) -> [f32; config::WAVETABLE_LEN] {
    let freq = freq_hz.clamp(1.0, sample_rate * 0.45);
    let mut osc = Osc::new(sample_rate);
    let mut filter = Biquad::new(sample_rate);
    filter.set(voice.filter_type, voice.cutoff_hz, voice.resonance);

    let tick = |osc: &mut Osc, filter: &mut Biquad| {
        let raw = osc.tick_wavetable(freq, &voice.wavetable) * voice.osc_level;
        fx::drive(filter.process(raw), voice.drive)
    };

    let period = (sample_rate / freq).round().max(2.0) as usize;
    // Settle the (stateful) filter over several cycles before capturing.
    for _ in 0..period * 8 {
        tick(&mut osc, &mut filter);
    }
    // Capture one period, then resample to the display table length.
    let cycle: Vec<f32> = (0..period).map(|_| tick(&mut osc, &mut filter)).collect();
    let mut table = [0.0f32; config::WAVETABLE_LEN];
    for (i, t) in table.iter_mut().enumerate() {
        let pos = i as f32 / config::WAVETABLE_LEN as f32 * period as f32;
        let a = pos as usize % period;
        let b = (a + 1) % period;
        *t = cycle[a] + (cycle[b] - cycle[a]) * (pos - pos.floor());
    }
    table
}

/// Builds one cycle of the wave for a given `roughness` (0…1), normalized to
/// `[-1, 1]`. At 0 it's a pure sine; as roughness rises the upper harmonics
/// fill in (`1/k` at full roughness → a band-limited saw).
pub fn wavetable_from_roughness(roughness: f32) -> [f32; config::WAVETABLE_LEN] {
    let r = roughness.clamp(0.0, 1.0);
    let mut table = [0.0f32; config::WAVETABLE_LEN];
    let mut peak = 0.0f32;
    for (i, sample) in table.iter_mut().enumerate() {
        let phase = i as f32 / config::WAVETABLE_LEN as f32;
        let mut v = 0.0;
        for k in 1..=HARMONICS {
            // Fundamental always present; higher harmonics grow with roughness.
            let amp = if k == 1 {
                1.0
            } else {
                r.powi(k as i32 - 1) / k as f32
            };
            v += amp * (std::f32::consts::TAU * k as f32 * phase).sin();
        }
        *sample = v;
        peak = peak.max(v.abs());
    }
    if peak > 1e-6 {
        for sample in table.iter_mut() {
            *sample /= peak;
        }
    }
    table
}
