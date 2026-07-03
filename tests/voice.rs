//! Monophonic voice integration tests.

use cymatik::dsp::voice::{Voice, VoiceParams};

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
        filter_env_amount: 3.0,
        ..VoiceParams::default()
    };
    v.set_params(&params);
    v.note_on();
    for _ in 0..SR as usize {
        let s = v.process();
        assert!(s.is_finite() && s.abs() < 4.0, "unbounded sample: {s}");
    }
}

/// Average energy of `n` samples starting `skip` samples in.
fn window_rms(v: &mut Voice, skip: usize, n: usize) -> f32 {
    for _ in 0..skip {
        v.process();
    }
    let sum_sq: f32 = (0..n).map(|_| v.process()).map(|s| s * s).sum();
    (sum_sq / n as f32).sqrt()
}

#[test]
fn filter_envelope_opens_then_closes() {
    use cymatik::dsp::env::AdsrParams;
    use cymatik::dsp::osc::Waveform;

    // A saw through a low cutoff: with a positive filter-envelope amount the
    // filter opens on attack (more energy passes) and closes as the envelope
    // decays to zero — so early energy should exceed later energy.
    let params = VoiceParams {
        waveform: Waveform::Saw,
        freq_hz: 220.0,
        cutoff_hz: 300.0,
        filter_env_amount: 4.0,
        filter_env: AdsrParams {
            attack: 0.001,
            decay: 0.05,
            sustain: 0.0,
            release: 0.2,
        },
        // Long amp envelope so amplitude is roughly flat across the measurement.
        adsr: AdsrParams {
            attack: 0.001,
            decay: 0.0,
            sustain: 1.0,
            release: 0.2,
        },
        ..VoiceParams::default()
    };

    let mut v = Voice::new(SR);
    v.set_params(&params);
    v.note_on();
    let early = window_rms(&mut v, 0, 1_000);
    let late = window_rms(&mut v, 4_000, 1_000);
    assert!(
        early > late * 1.2,
        "filter env should open then close: early={early}, late={late}"
    );
}
