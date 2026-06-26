//! ADSR envelope integration tests.

use sound_vis::dsp::env::{Adsr, AdsrParams};

const SR: f32 = 48_000.0;

fn params() -> AdsrParams {
    AdsrParams {
        attack: 0.01,
        decay: 0.02,
        sustain: 0.5,
        release: 0.05,
    }
}

#[test]
fn idle_is_silent_and_inactive() {
    let mut env = Adsr::new(SR);
    assert!(!env.is_active());
    assert_eq!(env.tick(&params()), 0.0);
}

#[test]
fn attack_reaches_peak_then_decays_to_sustain() {
    let p = params();
    let mut env = Adsr::new(SR);
    env.note_on();
    assert!(env.is_active());

    // Run well past attack+decay; level should settle at sustain.
    let mut peaked = false;
    for _ in 0..((p.attack + p.decay + 0.02) * SR) as usize {
        let v = env.tick(&p);
        if v >= 0.999 {
            peaked = true;
        }
    }
    assert!(peaked, "attack never reached peak");
    assert!((env.tick(&p) - p.sustain).abs() < 1e-3);
}

#[test]
fn release_falls_to_zero_and_goes_idle() {
    let p = params();
    let mut env = Adsr::new(SR);
    env.note_on();
    for _ in 0..((p.attack + p.decay + 0.02) * SR) as usize {
        env.tick(&p);
    }
    env.note_off(&p);
    for _ in 0..((p.release + 0.02) * SR) as usize {
        env.tick(&p);
    }
    assert_eq!(env.tick(&p), 0.0);
    assert!(!env.is_active());
}
