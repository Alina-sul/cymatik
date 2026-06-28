//! Pitch-conversion integration tests.

use sound_vis::dsp::pitch::{cents_to_ratio, hz_to_midi, midi_to_hz};

#[test]
fn midi_reference_pitches() {
    // A4 = 440 Hz, A5 = 880 Hz, A3 = 220 Hz.
    assert!((midi_to_hz(69) - 440.0).abs() < 1e-3);
    assert!((midi_to_hz(81) - 880.0).abs() < 1e-2);
    assert!((midi_to_hz(57) - 220.0).abs() < 1e-2);
    // Middle C (C4) ≈ 261.63 Hz.
    assert!((midi_to_hz(60) - 261.63).abs() < 0.1);
}

#[test]
fn hz_to_midi_inverts_midi_to_hz() {
    for note in [21u8, 60, 69, 81, 108] {
        let recovered = hz_to_midi(midi_to_hz(note)).round() as u8;
        assert_eq!(recovered, note);
    }
}

#[test]
fn cents_ratio_is_an_octave_at_1200() {
    assert!((cents_to_ratio(1200.0) - 2.0).abs() < 1e-4);
    assert!((cents_to_ratio(-1200.0) - 0.5).abs() < 1e-4);
    assert!((cents_to_ratio(0.0) - 1.0).abs() < 1e-9);
}
