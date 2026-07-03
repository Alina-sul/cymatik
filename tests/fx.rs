//! Effects (drive + delay) integration tests.

use cymatik::dsp::fx::{Delay, drive};

const SR: f32 = 48_000.0;

#[test]
fn drive_zero_is_passthrough() {
    for x in [-1.0, -0.3, 0.0, 0.5, 1.0] {
        assert_eq!(drive(x, 0.0), x);
    }
}

#[test]
fn drive_stays_bounded_and_odd() {
    // Full-scale input stays within [-1, 1] at any drive amount...
    for amount in [0.1, 0.5, 1.0] {
        for x in [-1.0, -0.5, 0.5, 1.0] {
            let y = drive(x, amount);
            assert!(y.abs() <= 1.0 + 1e-4, "unbounded: drive({x},{amount})={y}");
        }
        // ...and the shaper is odd: drive(-x) == -drive(x).
        assert!((drive(0.4, amount) + drive(-0.4, amount)).abs() < 1e-4);
    }
}

#[test]
fn drive_adds_gain_to_small_signals() {
    // A quiet signal is pushed up (more harmonics / apparent loudness).
    let quiet = 0.1;
    assert!(drive(quiet, 1.0) > quiet);
}

#[test]
fn delay_echoes_after_the_delay_time() {
    let mut delay = Delay::new(SR);
    let time = 0.01; // 480 samples
    let echo_at = (time * SR) as usize;

    // Fully wet, no feedback: an impulse should reappear ~echo_at samples later.
    let first = delay.process(1.0, time, 0.0, 1.0);
    assert!(
        first.abs() < 1e-6,
        "wet output should be silent before the echo"
    );

    let mut peak_index = 0;
    let mut peak = 0.0;
    for i in 1..echo_at + 50 {
        let y = delay.process(0.0, time, 0.0, 1.0);
        if y.abs() > peak {
            peak = y.abs();
            peak_index = i;
        }
    }
    assert!(peak > 0.5, "echo too weak: {peak}");
    assert!(
        (peak_index as i32 - echo_at as i32).abs() <= 1,
        "echo at {peak_index}, expected ~{echo_at}"
    );
}

#[test]
fn delay_feedback_repeats_and_decays() {
    let mut delay = Delay::new(SR);
    let time = 0.005; // 240 samples
    let step = (time * SR) as usize;

    delay.process(1.0, time, 0.5, 1.0);
    let mut echoes = Vec::new();
    for i in 1..step * 3 + 10 {
        let y = delay.process(0.0, time, 0.5, 1.0);
        if i % step == 0 {
            echoes.push(y.abs());
        }
    }
    // Successive echoes should shrink (feedback < 1).
    assert!(echoes.len() >= 2);
    assert!(echoes[1] < echoes[0], "echoes should decay: {echoes:?}");
}

#[test]
fn delay_dry_mix_is_passthrough() {
    let mut delay = Delay::new(SR);
    // mix = 0 → output equals the dry input.
    assert_eq!(delay.process(0.7, 0.2, 0.5, 0.0), 0.7);
}

#[test]
fn delay_output_stays_finite_at_max_feedback() {
    let mut delay = Delay::new(SR);
    for _ in 0..SR as usize {
        let y = delay.process(0.5, 0.1, 0.9, 1.0);
        assert!(y.is_finite() && y.abs() < 100.0, "delay unstable: {y}");
    }
}
