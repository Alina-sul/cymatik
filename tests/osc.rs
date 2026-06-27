//! Oscillator integration tests.

use sound_vis::dsp::osc::{Osc, Waveform};

const SR: f32 = 48_000.0;

#[test]
fn index_roundtrips() {
    for w in [
        Waveform::Sine,
        Waveform::Triangle,
        Waveform::Saw,
        Waveform::Square,
    ] {
        assert_eq!(Waveform::from_index(w.to_index()), w);
    }
    // Out-of-range falls back to Sine.
    assert_eq!(Waveform::from_index(99), Waveform::Sine);
}

#[test]
fn output_stays_in_range() {
    for wave in [
        Waveform::Sine,
        Waveform::Triangle,
        Waveform::Saw,
        Waveform::Square,
    ] {
        let mut osc = Osc::new(SR);
        for _ in 0..SR as usize {
            let s = osc.tick(440.0, wave);
            assert!((-1.0..=1.0).contains(&s), "{wave:?} produced {s}");
        }
    }
}

#[test]
fn square_is_bipolar() {
    // 100 Hz → 480-sample period at this rate. Sample well inside each half
    // (away from the 0.5 boundary) so f32 phase drift can't flip the sign.
    let mut osc = Osc::new(SR);
    // First sample sits in the first half → +1.
    assert_eq!(osc.tick(100.0, Waveform::Square), 1.0);
    // Advance ~70% into the period → second half → -1.
    for _ in 0..(480 * 7 / 10 - 1) {
        osc.tick(100.0, Waveform::Square);
    }
    assert_eq!(osc.tick(100.0, Waveform::Square), -1.0);
}

#[test]
fn phase_wraps_and_period_matches_frequency() {
    // A 100 Hz saw advanced exactly one period (480 samples) returns near its
    // start. Few accumulations keep f32 drift negligible.
    let mut osc = Osc::new(SR);
    let start = osc.tick(100.0, Waveform::Saw);
    for _ in 0..(480 - 1) {
        osc.tick(100.0, Waveform::Saw);
    }
    let after_one_period = osc.tick(100.0, Waveform::Saw);
    assert!((after_one_period - start).abs() < 1e-3);
}
