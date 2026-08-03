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
use crate::dsp::lfo::LfoTarget;
use crate::dsp::osc::Osc;
use crate::dsp::voice::VoiceParams;

/// Harmonics summed to build the wave; enough for an audibly bright top.
const HARMONICS: usize = 16;

/// The most partials a shape's depth can stack (one "wave-line" per partial) —
/// a deep shape is dense with harmonics.
pub const MAX_FORM_PARTIALS: usize = 12;

/// The number of partials a shape's depth (`half.z / HALF_Z`, 0…1) stacks:
/// shallow = 1 (a pure tone, one line), full depth = [`MAX_FORM_PARTIALS`].
pub fn partials_for_depth(depth_frac: f32) -> usize {
    1 + (depth_frac.clamp(0.0, 1.0) * (MAX_FORM_PARTIALS - 1) as f32).round() as usize
}

/// Amplitude of the `k`-th partial (1 = fundamental) for a given `roughness` —
/// a `1/k^(2−roughness)` spectral tilt. Smooth (0) falls off steeply (mellow);
/// jagged (1) falls off as `1/k` (a bright saw). The fundamental is always 1,
/// so **one** partial is a pure sine; **depth** decides how many are summed.
pub fn partial_amp(roughness: f32, k: usize) -> f32 {
    1.0 / (k as f32).powf(2.0 - roughness.clamp(0.0, 1.0))
}

/// Builds one cycle by summing `partials` harmonics at the `roughness` tilt,
/// normalized to `[-1, 1]`. 1 partial = a pure sine; more = richer.
pub fn wavetable_from_form(roughness: f32, partials: usize) -> [f32; config::WAVETABLE_LEN] {
    let k_max = partials.clamp(1, HARMONICS);
    let mut table = [0.0f32; config::WAVETABLE_LEN];
    let mut peak = 1e-6f32;
    for (i, sample) in table.iter_mut().enumerate() {
        let phase = i as f32 / config::WAVETABLE_LEN as f32;
        let mut v = 0.0;
        for k in 1..=k_max {
            v += partial_amp(roughness, k) * (std::f32::consts::TAU * k as f32 * phase).sin();
        }
        *sample = v;
        peak = peak.max(v.abs());
    }
    for sample in table.iter_mut() {
        *sample /= peak;
    }
    table
}

/// Per-partial amplitudes **after the shape's tone shaping**, for drawing each
/// harmonic as its own wave-line: partial `k` = its amplitude times the filter's
/// magnitude at `k·freq_hz`, so closing the filter visibly shrinks the upper
/// lines. **Drive** brightens the tilt (it adds upper harmonics), so a driven
/// form grows its higher lines. Slots past `partials` are zero.
pub fn filtered_partials(
    roughness: f32,
    partials: usize,
    voice: &VoiceParams,
    freq_hz: f32,
    sample_rate: f32,
) -> [f32; MAX_FORM_PARTIALS] {
    let mut filter = Biquad::new(sample_rate);
    filter.set(voice.filter_type, voice.cutoff_hz, voice.resonance);
    // Drive adds harmonics → treat it as strong extra spectral tilt so it
    // clearly brightens/busies the form (capped so the fundamental still leads).
    let tilt = (roughness + voice.drive * 1.2).clamp(0.0, 1.6);
    let mut amps = [0.0f32; MAX_FORM_PARTIALS];
    for (k, amp) in amps
        .iter_mut()
        .enumerate()
        .take(partials.clamp(1, MAX_FORM_PARTIALS))
    {
        let harmonic = k + 1;
        *amp = partial_amp(tilt, harmonic) * filter.magnitude(freq_hz * harmonic as f32);
    }
    amps
}

/// The envelope's amplitude hull sampled across a shape's length, for scaling
/// the drawn harmonics along X (attack rises … release fades).
pub fn envelope_hull(voice: &VoiceParams) -> [f32; config::WAVETABLE_LEN] {
    let mut hull = [0.0f32; config::WAVETABLE_LEN];
    for (i, h) in hull.iter_mut().enumerate() {
        *h = adsr_hull(&voice.adsr, i as f32 / (config::WAVETABLE_LEN - 1) as f32);
    }
    hull
}

/// Vertical wobble of the whole form at time `time_s`, for **animating the
/// LFO**: when the LFO is on the surface bobs up and down at its rate, deeper
/// with its depth. `0` when the LFO is off. The caller adds this to the drawn
/// baseline each frame, so the form visibly wobbles as the LFO runs.
pub fn lfo_wobble(voice: &VoiceParams, time_s: f32) -> f32 {
    if voice.lfo_target == LfoTarget::Off {
        return 0.0;
    }
    voice.lfo_depth * 0.35 * (std::f32::consts::TAU * voice.lfo_rate * time_s).sin()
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
