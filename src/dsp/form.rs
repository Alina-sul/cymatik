//! Form → sound: a shape's solid form generates its waveform.
//!
//! The through-line is *the shape is the sound*. A shape's [`Primitive`]
//! (sphere/box/pyramid) is its **timbre family** — which harmonics exist —
//! and `roughness` (0…1) is the smooth↔jagged texture on top: a **round,
//! smooth** form (0) damps the overtones; a **jagged, spiky** form (1) tilts
//! them bright. The same partials drive both the oscillator (the tone) and
//! the ripples on the shape's drawn shell (its look), so form and sound
//! can't disagree.

use crate::dsp::config;
use crate::dsp::env::AdsrParams;
use crate::dsp::filter::{Biquad, FilterType};
use crate::dsp::lfo::LfoTarget;
use crate::dsp::voice::VoiceParams;

/// Harmonics summed to build the wave; enough for an audibly bright top.
const HARMONICS: usize = 16;

/// A shape's starting solid — and its base **timbre family**. The primitive
/// decides *which* harmonics exist; `roughness` then tilts their strengths.
/// Look and sound can't disagree: the same family gates the audio wavetable
/// and the surface ripples drawn on the shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Primitive {
    /// Pure / round: fundamental-heavy (overtones damped).
    #[default]
    Sphere,
    /// Hollow: odd harmonics only (the square family).
    Box,
    /// Bright: all harmonics (the saw family).
    Pyramid,
}

/// Base weight of harmonic `k` (1 = fundamental) in a primitive's family —
/// multiplied with the [`partial_amp`] roughness tilt. The fundamental is
/// always 1, so every primitive at one partial is a pure sine.
pub fn harmonic_family_weight(primitive: Primitive, k: usize) -> f32 {
    if k == 1 {
        return 1.0;
    }
    match primitive {
        Primitive::Sphere => config::SPHERE_OVERTONE_WEIGHT,
        Primitive::Box => {
            if k % 2 == 1 {
                1.0
            } else {
                0.0
            }
        }
        Primitive::Pyramid => 1.0,
    }
}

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

/// Sculpt-field rows along the shape's length (u). 32 keeps the highest form
/// harmonic (12) safely below the profile's Nyquist (16).
pub const SCULPT_U: usize = 32;
/// Sculpt-field columns around the cross-section perimeter (t, wrapping).
pub const SCULPT_T: usize = 16;
/// Brush falloff along the length (σ in u units).
pub const SCULPT_SIGMA_U: f32 = 0.08;
/// Brush falloff around the perimeter (σ in t units, wrap-aware).
pub const SCULPT_SIGMA_T: f32 = 0.10;
/// How much one `smooth` press relaxes the sculpt toward flat.
pub const SCULPT_RELAX: f32 = 0.5;

/// A shape's hand-sculpted surface: radial displacement over the shell chart
/// (`u` = length ∈ [0,1], `t` = cross-section perimeter fraction ∈ [0,1),
/// wrapping). 0 = untouched, ±1 = the full sculpt share outward/inward. The
/// crafted geometry is audible: [`sculpt_partials`] reads the field's
/// along-length repetition into added harmonics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SculptField {
    /// Row-major `[u][t]` cells, each in `[-1, 1]`.
    pub cells: [[f32; SCULPT_T]; SCULPT_U],
}

impl Default for SculptField {
    fn default() -> Self {
        Self {
            cells: [[0.0; SCULPT_T]; SCULPT_U],
        }
    }
}

impl SculptField {
    /// True when nothing is sculpted — the fast path everywhere.
    pub fn is_flat(&self) -> bool {
        self.cells.iter().flatten().all(|&c| c == 0.0)
    }

    /// Bilinear sample at (`u`, `t`): clamped along the length, wrapping
    /// around the perimeter. Cell centers sit at `(i + 0.5) / N`.
    pub fn sample(&self, u: f32, t: f32) -> f32 {
        let x = (u.clamp(0.0, 1.0) * SCULPT_U as f32 - 0.5).clamp(0.0, (SCULPT_U - 1) as f32);
        let (i, fx) = (x as usize, x - (x as usize) as f32);
        let i1 = (i + 1).min(SCULPT_U - 1);
        let y = t.rem_euclid(1.0) * SCULPT_T as f32 - 0.5;
        let y = if y < 0.0 { y + SCULPT_T as f32 } else { y };
        let (j, fy) = (y as usize % SCULPT_T, y - y.floor());
        let j1 = (j + 1) % SCULPT_T;
        let row = |i: usize| self.cells[i][j] * (1.0 - fy) + self.cells[i][j1] * fy;
        row(i) * (1.0 - fx) + row(i1) * fx
    }

    /// Adds a soft round bump centered at (`u0`, `t0`): a Gaussian in the
    /// chart (wrap-aware in `t`), scaled by `gain` (negative = push in).
    /// Cells stay clamped to `[-1, 1]`.
    pub fn dab(&mut self, u0: f32, t0: f32, gain: f32) {
        for (i, row) in self.cells.iter_mut().enumerate() {
            let du = (i as f32 + 0.5) / SCULPT_U as f32 - u0;
            for (j, cell) in row.iter_mut().enumerate() {
                let dt = ((j as f32 + 0.5) / SCULPT_T as f32 - t0).rem_euclid(1.0);
                let dt = dt.min(1.0 - dt);
                let falloff = (-(du * du) / (SCULPT_SIGMA_U * SCULPT_SIGMA_U)
                    - (dt * dt) / (SCULPT_SIGMA_T * SCULPT_SIGMA_T))
                    .exp();
                *cell = (*cell + gain * falloff).clamp(-1.0, 1.0);
            }
        }
    }

    /// Relaxes the whole field toward flat by `amount` (0…1), snapping
    /// near-zero cells to exactly 0 so repeated presses reach `is_flat`.
    pub fn relax(&mut self, amount: f32) {
        let keep = (1.0 - amount.clamp(0.0, 1.0)).max(0.0);
        for cell in self.cells.iter_mut().flatten() {
            *cell *= keep;
            if cell.abs() < 1e-3 {
                *cell = 0.0;
            }
        }
    }
}

/// The harmonic content of a sculpt: the field's θ-averaged length profile is
/// projected onto each harmonic (cos + sin magnitude, so only the bump's
/// *repetition rate* matters, not where it sits). Slot `k−1` = the strength a
/// sculpt adds to harmonic `k` in [`wavetable_from_form`].
pub fn sculpt_partials(field: &SculptField) -> [f32; MAX_FORM_PARTIALS] {
    let mut amps = [0.0f32; MAX_FORM_PARTIALS];
    if field.is_flat() {
        return amps;
    }
    // θ-average: the along-length profile the harmonics read.
    let mut profile = [0.0f32; SCULPT_U];
    for (i, p) in profile.iter_mut().enumerate() {
        *p = field.cells[i].iter().sum::<f32>() / SCULPT_T as f32;
    }
    for (slot, amp) in amps.iter_mut().enumerate() {
        let k = (slot + 1) as f32;
        let (mut a, mut b) = (0.0f32, 0.0f32);
        for (i, &p) in profile.iter().enumerate() {
            let phase = std::f32::consts::TAU * k * (i as f32 + 0.5) / SCULPT_U as f32;
            a += p * phase.cos();
            b += p * phase.sin();
        }
        *amp = 2.0 / SCULPT_U as f32 * (a * a + b * b).sqrt();
    }
    amps
}

/// Builds one cycle by summing the `primitive`'s family harmonics — up to
/// `partials` of them, at the `roughness` tilt — plus the harmonics the
/// `sculpt` adds ([`sculpt_partials`] × [`config::SCULPT_HARMONIC_GAIN`],
/// capped at 1 each), normalized to `[-1, 1]`. 1 partial + a flat sculpt = a
/// pure sine for every primitive. Sculpt harmonics bypass the family and
/// depth gates: a bump you can see must sound, even on a thin shape or in a
/// box's even slot.
pub fn wavetable_from_form(
    primitive: Primitive,
    roughness: f32,
    partials: usize,
    sculpt: &SculptField,
) -> [f32; config::WAVETABLE_LEN] {
    let k_max = partials.clamp(1, HARMONICS);
    let sculpt_amps = sculpt_partials(sculpt);
    // Per-harmonic amplitudes: the primitive's gated tilt + the sculpt's add.
    let mut amps = [0.0f32; HARMONICS];
    for (slot, amp) in amps.iter_mut().enumerate() {
        let k = slot + 1;
        if k <= k_max {
            *amp = harmonic_family_weight(primitive, k) * partial_amp(roughness, k);
        }
        if k <= MAX_FORM_PARTIALS {
            *amp += (config::SCULPT_HARMONIC_GAIN * sculpt_amps[k - 1]).min(1.0);
        }
    }
    let mut table = [0.0f32; config::WAVETABLE_LEN];
    let mut peak = 1e-6f32;
    for (i, sample) in table.iter_mut().enumerate() {
        let phase = i as f32 / config::WAVETABLE_LEN as f32;
        let mut v = 0.0;
        for (slot, &amp) in amps.iter().enumerate() {
            v += amp * (std::f32::consts::TAU * (slot + 1) as f32 * phase).sin();
        }
        *sample = v;
        peak = peak.max(v.abs());
    }
    for sample in table.iter_mut() {
        *sample /= peak;
    }
    table
}

/// The filter + drive settings that shape a form's partials — the slice of a
/// voice that [`filtered_partials`] reads, so a caller sweeping one field (the
/// filter LFO) needn't copy a whole `VoiceParams` to do it.
#[derive(Clone, Copy, Debug)]
pub struct ToneShaping {
    pub filter_type: FilterType,
    pub cutoff_hz: f32,
    pub resonance: f32,
    pub drive: f32,
}

impl From<&VoiceParams> for ToneShaping {
    fn from(v: &VoiceParams) -> Self {
        Self {
            filter_type: v.filter_type,
            cutoff_hz: v.cutoff_hz,
            resonance: v.resonance,
            drive: v.drive,
        }
    }
}

/// Per-partial amplitudes **after the shape's tone shaping**, for displacing
/// the shell's surface: partial `k` = its family-weighted amplitude times the
/// filter's magnitude at `k·freq_hz`, so closing the filter visibly smooths
/// the surface. **Drive** brightens the tilt (it adds upper harmonics), so a
/// driven form grows its higher ripples. A box's even slots are zero (its
/// family has none), so its shell ripples only at odd orders. Slots past
/// `partials` are zero.
pub fn filtered_partials(
    primitive: Primitive,
    roughness: f32,
    partials: usize,
    tone: ToneShaping,
    freq_hz: f32,
    sample_rate: f32,
) -> [f32; MAX_FORM_PARTIALS] {
    let mut filter = Biquad::new(sample_rate);
    filter.set(tone.filter_type, tone.cutoff_hz, tone.resonance);
    // Drive adds harmonics → treat it as strong extra spectral tilt so it
    // clearly brightens/busies the form (capped so the fundamental still leads).
    let tilt = (roughness + tone.drive * 1.2).clamp(0.0, 1.6);
    let mut amps = [0.0f32; MAX_FORM_PARTIALS];
    for (k, amp) in amps
        .iter_mut()
        .enumerate()
        .take(partials.clamp(1, MAX_FORM_PARTIALS))
    {
        let harmonic = k + 1;
        *amp = harmonic_family_weight(primitive, harmonic)
            * partial_amp(tilt, harmonic)
            * filter.magnitude(freq_hz * harmonic as f32);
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

/// One raw bipolar LFO sample (`[-1, 1]`) at animation `phase` (in turns), or
/// `0` when the LFO is off. The caller advances `phase` by `rate·dt` each frame
/// and feeds this to [`crate::dsp::lfo::LfoTarget::modulation`], so the form
/// animates by exactly what the *sound* is modulated by.
pub fn lfo_sample(voice: &VoiceParams, phase: f32) -> f32 {
    if voice.lfo_target == LfoTarget::Off {
        return 0.0;
    }
    (std::f32::consts::TAU * phase).sin()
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
