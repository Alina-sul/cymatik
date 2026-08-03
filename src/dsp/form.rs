//! Form → sound: a shape's outline generates its waveform.
//!
//! Phase E's through-line is *the shape is the sound*. `roughness` (0…1) is the
//! smooth↔jagged control: it shapes one cycle of the wave — a **round, smooth**
//! form (0) sounds as a pure sine; a **jagged, spiky** form (1) grows harmonics
//! toward a bright saw. The same table drives both the oscillator (the tone)
//! and the shape's on-stage silhouette (its look), so form and sound can't
//! disagree.

use crate::dsp::config;
use crate::dsp::env::AdsrParams;
use crate::dsp::filter::Biquad;
use crate::dsp::fx;
use crate::dsp::osc::Osc;
use crate::dsp::voice::VoiceParams;

/// Harmonics summed to build the wave; enough for an audibly bright top.
const HARMONICS: usize = 16;

/// The most partials a shape's depth can stack (one "wave-line" per partial).
pub const MAX_FORM_PARTIALS: usize = 8;

/// The number of partials a shape's depth (`half.z / HALF_Z`, 0…1) stacks:
/// shallow = 1 (a pure tone, one line), full depth = [`MAX_FORM_PARTIALS`].
pub fn partials_for_depth(depth_frac: f32) -> usize {
    1 + (depth_frac.clamp(0.0, 1.0) * (MAX_FORM_PARTIALS - 1) as f32).round() as usize
}

/// Builds one cycle from a `roughness` (0…1, the spectral tilt of the upper
/// partials) summed over `partials` harmonics (the depth-driven count). One
/// partial is a pure sine regardless of roughness; more partials add richness.
pub fn wavetable_from_form(roughness: f32, partials: usize) -> [f32; config::WAVETABLE_LEN] {
    let r = roughness.clamp(0.0, 1.0);
    let k_max = partials.clamp(1, HARMONICS);
    let mut table = [0.0f32; config::WAVETABLE_LEN];
    let mut peak = 1e-6f32;
    for (i, sample) in table.iter_mut().enumerate() {
        let phase = i as f32 / config::WAVETABLE_LEN as f32;
        let mut v = 0.0;
        for k in 1..=k_max {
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
    for sample in table.iter_mut() {
        *sample /= peak;
    }
    table
}

/// Carrier cycles drawn across a shape's length, under its envelope hull.
const FORM_CYCLES: f32 = 4.0;

/// The full **form profile** drawn across a shape's length: its tone cycle
/// (osc → filter → drive) repeated `FORM_CYCLES` times, each point scaled by
/// the envelope's amplitude hull (attack rises, decay dips to sustain, then a
/// release fade) — so the outline shows the note over time and *every* voice
/// stage (tone + envelope) reshapes the form. Values in `[-1, 1]`.
pub fn render_form_profile(
    voice: &VoiceParams,
    freq_hz: f32,
    sample_rate: f32,
) -> [f32; config::WAVETABLE_LEN] {
    let tone = render_tone_cycle(voice, freq_hz, sample_rate);
    let mut profile = [0.0f32; config::WAVETABLE_LEN];
    for (i, p) in profile.iter_mut().enumerate() {
        let f = i as f32 / (config::WAVETABLE_LEN - 1) as f32;
        // Carrier: sample the tone cycle, wrapping `FORM_CYCLES` times.
        let phase = (f * FORM_CYCLES).fract();
        let idx = ((phase * tone.len() as f32) as usize).min(tone.len() - 1);
        *p = tone[idx] * adsr_hull(&voice.adsr, f);
    }
    profile
}

/// The envelope's amplitude hull at normalized position `f` (0 = note start,
/// 1 = end) — attack `0→1`, decay `1→sustain`, a sustain hold, then release
/// `sustain→0`. The A/D/R *times* set the segment widths (a longer attack is a
/// wider rise), so each envelope knob visibly reshapes the drawn form.
fn adsr_hull(a: &AdsrParams, f: f32) -> f32 {
    // A sustain-hold width so the level is always visible even at 0 times.
    let hold = 0.25 * (a.attack + a.decay + a.release).max(0.1);
    let total = a.attack + a.decay + hold + a.release;
    if total <= 0.0 {
        return a.sustain;
    }
    let t = f * total;
    if t < a.attack {
        t / a.attack // 0 → 1
    } else if t < a.attack + a.decay {
        1.0 + (a.sustain - 1.0) * (t - a.attack) / a.decay // 1 → sustain
    } else if t < a.attack + a.decay + hold {
        a.sustain // hold
    } else {
        let into_release = t - a.attack - a.decay - hold;
        a.sustain * (1.0 - into_release / a.release.max(1e-6)) // sustain → 0
    }
}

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

/// Builds one cycle for a `roughness` (0…1) with the full harmonic set — a
/// shape at full depth. At 0 it's a pure sine; as roughness rises the upper
/// harmonics fill in toward a band-limited saw. Thin-shape / depth-limited
/// forms use [`wavetable_from_form`] with fewer partials.
pub fn wavetable_from_roughness(roughness: f32) -> [f32; config::WAVETABLE_LEN] {
    wavetable_from_form(roughness, HARMONICS)
}
