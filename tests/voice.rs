//! Monophonic voice integration tests.

use sound_vis::dsp::voice::{Voice, VoiceParams};

const SR: f32 = 48_000.0;

#[test]
fn silent_until_note_on() {
    let mut v = Voice::new(SR);
    v.set_params(&VoiceParams::default());
    assert!(!v.is_active());
    for _ in 0..100 {
        assert_eq!(v.process(), 0.0);
    }
}

#[test]
fn produces_sound_after_note_on() {
    let mut v = Voice::new(SR);
    let params = VoiceParams {
        freq_hz: 440.0,
        ..VoiceParams::default()
    };
    v.set_params(&params);
    v.note_on();
    assert!(v.is_active());
    let mut peak = 0.0f32;
    for _ in 0..(SR as usize / 10) {
        peak = peak.max(v.process().abs());
    }
    assert!(peak > 0.1, "voice too quiet: {peak}");
}

#[test]
fn output_bounded() {
    let mut v = Voice::new(SR);
    let params = VoiceParams {
        freq_hz: 220.0,
        noise_level: 0.5,
        resonance: 20.0,
        ..VoiceParams::default()
    };
    v.set_params(&params);
    v.note_on();
    for _ in 0..SR as usize {
        let s = v.process();
        assert!(s.is_finite() && s.abs() < 4.0, "unbounded sample: {s}");
    }
}
