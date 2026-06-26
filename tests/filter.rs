//! Biquad filter integration tests.

use sound_vis::dsp::filter::{Biquad, FilterType};

const SR: f32 = 48_000.0;

#[test]
fn index_maps_expected() {
    assert_eq!(FilterType::from_index(0), FilterType::Low);
    assert_eq!(FilterType::from_index(1), FilterType::High);
    assert_eq!(FilterType::from_index(2), FilterType::Band);
    assert_eq!(FilterType::from_index(7), FilterType::Low);
}

/// Steady-state gain of the filter at a given input frequency, measured as peak
/// output amplitude after the transient settles.
fn measure_gain(kind: FilterType, cutoff: f32, q: f32, test_hz: f32) -> f32 {
    let mut f = Biquad::new(SR);
    f.set(kind, cutoff, q);
    let mut phase = 0.0f32;
    let inc = test_hz / SR;
    let mut peak = 0.0f32;
    for i in 0..(SR as usize / 2) {
        let x = (phase * std::f32::consts::TAU).sin();
        phase += inc;
        if phase >= 1.0 {
            phase -= 1.0;
        }
        let y = f.process(x);
        // Ignore the first 10 ms of transient.
        if i > (SR as usize / 100) {
            peak = peak.max(y.abs());
        }
    }
    peak
}

#[test]
fn lowpass_passes_lows_blocks_highs() {
    let low = measure_gain(FilterType::Low, 1_000.0, 0.707, 100.0);
    let high = measure_gain(FilterType::Low, 1_000.0, 0.707, 12_000.0);
    assert!(low > 0.7, "low band too quiet: {low}");
    assert!(high < 0.1, "high band not attenuated: {high}");
    assert!(low > high);
}

#[test]
fn highpass_passes_highs_blocks_lows() {
    let low = measure_gain(FilterType::High, 1_000.0, 0.707, 100.0);
    let high = measure_gain(FilterType::High, 1_000.0, 0.707, 12_000.0);
    assert!(high > 0.7, "high band too quiet: {high}");
    assert!(low < 0.1, "low band not attenuated: {low}");
}

#[test]
fn stays_stable_on_noise() {
    // White-ish input must not blow up, even at high resonance.
    let mut f = Biquad::new(SR);
    f.set(FilterType::Band, 800.0, 25.0);
    let mut state = 0x9e37_79b9u32;
    for _ in 0..SR as usize {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let x = (state as f32 / u32::MAX as f32) * 2.0 - 1.0;
        let y = f.process(x);
        assert!(y.is_finite(), "filter produced non-finite output");
        assert!(y.abs() < 100.0, "filter unstable: {y}");
    }
}
