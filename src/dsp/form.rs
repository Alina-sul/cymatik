//! Form → sound: a shape's outline generates its waveform.
//!
//! Phase E's through-line is *the shape is the sound*. `roughness` (0…1) is the
//! smooth↔jagged control: it shapes one cycle of the wave — a **round, smooth**
//! form (0) sounds as a pure sine; a **jagged, spiky** form (1) grows harmonics
//! toward a bright saw. The same table drives both the oscillator (the tone)
//! and the shape's on-stage silhouette (its look), so form and sound can't
//! disagree.

use crate::dsp::config;

/// Harmonics summed to build the wave; enough for an audibly bright top.
const HARMONICS: usize = 16;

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
