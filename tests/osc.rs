//! Oscillator integration tests.

use cymatik::dsp::osc::{Osc, Waveform};

const SR: f32 = 48_000.0;

#[test]
fn index_roundtrips() {
    for w in [
        Waveform::Sine,
        Waveform::Triangle,
        Waveform::Saw,
        Waveform::Square,
        Waveform::Wavetable,
    ] {
        assert_eq!(Waveform::from_index(w.to_index()), w);
    }
    // Out-of-range falls back to Sine.
    assert_eq!(Waveform::from_index(99), Waveform::Sine);
}

#[test]
fn wavetable_reads_table_at_phase() {
    // A ramp table read at 1 Hz over one second (SR samples) should sweep once
    // from the table's start toward its end. At phase 0 the first sample is the
    // table's first entry; a quarter period in, it is near the quarter entry.
    let table: Vec<f32> = (0..512).map(|i| i as f32 / 512.0).collect();
    let mut osc = Osc::new(SR);

    let first = osc.tick_wavetable(1.0, &table);
    assert!(
        (first - table[0]).abs() < 1e-3,
        "phase 0 → table[0], got {first}"
    );

    // Advance a quarter of the one-second period.
    for _ in 0..(SR as usize / 4 - 1) {
        osc.tick_wavetable(1.0, &table);
    }
    let quarter = osc.tick_wavetable(1.0, &table);
    assert!(
        (quarter - 0.25).abs() < 1e-2,
        "quarter period → ~0.25, got {quarter}"
    );
}

#[test]
fn wavetable_output_stays_in_range() {
    // A full-scale square table must never read outside [-1, 1], including the
    // interpolated wrap between the last and first samples.
    let table: Vec<f32> = (0..256).map(|i| if i < 128 { 1.0 } else { -1.0 }).collect();
    let mut osc = Osc::new(SR);
    for _ in 0..SR as usize {
        let s = osc.tick_wavetable(440.0, &table);
        assert!((-1.0..=1.0).contains(&s), "wavetable produced {s}");
    }
}

#[test]
fn empty_wavetable_is_silent() {
    let mut osc = Osc::new(SR);
    assert_eq!(osc.tick_wavetable(440.0, &[]), 0.0);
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
