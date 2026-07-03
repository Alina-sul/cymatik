//! Measurement / analysis integration tests.

use cymatik::measure::{Analyzer, dominant_frequency, linear_to_db, peak, rms, spectral_centroid};

const SR: f32 = 48_000.0;

/// Fills a buffer with `n` samples of a sine at `hz`.
fn sine(hz: f32, n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| (std::f32::consts::TAU * hz * i as f32 / SR).sin())
        .collect()
}

#[test]
fn db_conversion_and_floor() {
    assert!((linear_to_db(1.0) - 0.0).abs() < 1e-4);
    assert!((linear_to_db(0.5) - -6.02).abs() < 0.1);
    // Silence and negatives clamp to the floor.
    assert_eq!(linear_to_db(0.0), -100.0);
    assert_eq!(linear_to_db(-0.3), -100.0);
}

#[test]
fn rms_and_peak_of_full_scale_sine() {
    let s = sine(1_000.0, 4_800);
    // A unit sine has RMS ≈ 1/√2 and peak ≈ 1.
    assert!((rms(&s) - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.01);
    assert!((peak(&s) - 1.0).abs() < 0.01);
}

#[test]
fn empty_windows_are_safe() {
    assert_eq!(rms(&[]), 0.0);
    assert_eq!(peak(&[]), 0.0);
    assert_eq!(dominant_frequency(&[], 1.0), 0.0);
    assert_eq!(spectral_centroid(&[], 1.0), 0.0);
}

#[test]
fn dominant_frequency_finds_the_peak_bin() {
    // A synthetic spectrum with a single spike at bin 10, bin_hz = 10 → 100 Hz.
    let mut spectrum = vec![0.0f32; 64];
    spectrum[10] = 1.0;
    let f = dominant_frequency(&spectrum, 10.0);
    assert!((f - 100.0).abs() < 1.0, "got {f}");
}

#[test]
fn centroid_is_between_two_equal_tones() {
    // Equal energy at bins 10 and 30 → centroid at bin 20 → 200 Hz (bin_hz 10).
    let mut spectrum = vec![0.0f32; 64];
    spectrum[10] = 1.0;
    spectrum[30] = 1.0;
    let c = spectral_centroid(&spectrum, 10.0);
    assert!((c - 200.0).abs() < 1.0, "got {c}");
}

#[test]
fn analyzer_recovers_a_sine_frequency() {
    let mut analyzer = Analyzer::default();
    let s = sine(440.0, 4_096);
    let f = analyzer.analyze(&s, SR);
    // Dominant frequency should land near 440 Hz (within one bin ≈ 23 Hz).
    assert!((f.freq_hz - 440.0).abs() < 25.0, "got {} Hz", f.freq_hz);
    // A near-full-scale sine sits close to 0 dBFS.
    assert!(f.rms_db > -6.0, "rms too low: {} dB", f.rms_db);
    assert!(f.peak_db > -3.0, "peak too low: {} dB", f.peak_db);
}

#[test]
fn analyzer_reports_floor_on_silence() {
    let mut analyzer = Analyzer::default();
    let silence = vec![0.0f32; 4_096];
    let f = analyzer.analyze(&silence, SR);
    // Silence must read at the dB floor, not 0 dB (which would be full scale).
    assert!(
        f.rms_db <= -100.0,
        "silence rms should be at floor: {}",
        f.rms_db
    );
    assert!(
        f.peak_db <= -100.0,
        "silence peak should be at floor: {}",
        f.peak_db
    );
    assert_eq!(f.freq_hz, 0.0);
    // The spectrum is zeroed on the idle path.
    assert!(analyzer.spectrum().iter().all(|&m| m == 0.0));
}

#[test]
fn analyzer_freezes_readout_below_the_silence_gate() {
    // A very quiet tone (~-83 dBFS) is below the analysis silence gate: the
    // frequency/centroid readouts are frozen at 0 rather than jittering on the
    // near-silent noise floor. (Loudness is still reported.)
    let mut analyzer = Analyzer::default();
    let quiet: Vec<f32> = sine(440.0, 4_096).iter().map(|s| s * 1e-4).collect();
    let f = analyzer.analyze(&quiet, SR);
    assert_eq!(f.freq_hz, 0.0, "freq should freeze below the gate");
    assert_eq!(f.centroid_hz, 0.0, "centroid should freeze below the gate");
    assert!(f.rms_db < -70.0, "loudness still reported: {}", f.rms_db);
}
