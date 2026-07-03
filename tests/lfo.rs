//! LFO integration tests.

use cymatik::dsp::lfo::{Lfo, LfoTarget};

const SR: f32 = 48_000.0;

#[test]
fn target_index_maps_expected() {
    assert_eq!(LfoTarget::from_index(0), LfoTarget::Off);
    assert_eq!(LfoTarget::from_index(1), LfoTarget::Pitch);
    assert_eq!(LfoTarget::from_index(2), LfoTarget::Filter);
    assert_eq!(LfoTarget::from_index(3), LfoTarget::Amp);
    assert_eq!(LfoTarget::from_index(9), LfoTarget::Off);
}

#[test]
fn output_stays_in_range_and_oscillates() {
    let mut lfo = Lfo::new(SR);
    let mut min = f32::MAX;
    let mut max = f32::MIN;
    // One second of a 5 Hz LFO.
    for _ in 0..SR as usize {
        let v = lfo.tick(5.0);
        assert!((-1.0..=1.0).contains(&v), "out of range: {v}");
        min = min.min(v);
        max = max.max(v);
    }
    // A sine LFO should reach close to both extremes over a second.
    assert!(
        max > 0.99 && min < -0.99,
        "did not swing fully: [{min}, {max}]"
    );
}

#[test]
fn period_matches_rate() {
    // A 100 Hz LFO advanced exactly one period (480 samples at this rate) returns
    // near its start. Few accumulations keep f32 phase drift negligible.
    let mut lfo = Lfo::new(SR);
    let start = lfo.tick(100.0);
    for _ in 0..(480 - 1) {
        lfo.tick(100.0);
    }
    let after_one_period = lfo.tick(100.0);
    assert!((after_one_period - start).abs() < 1e-3);
}
