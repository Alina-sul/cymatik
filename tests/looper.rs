//! Looper integration tests.

use cymatik::looper::{Looper, LooperControl};

const SR: f32 = 48_000.0;

/// Records `value` for `n` samples into the next free slot, then stops.
fn record_constant(looper: &mut Looper, control: &mut LooperControl, value: f32, n: usize) {
    control.record_version += 1;
    looper.apply_control(control);
    for _ in 0..n {
        looper.process(value);
    }
    control.record_version += 1;
    looper.apply_control(control);
}

#[test]
fn records_then_plays_back() {
    let mut looper = Looper::new(SR);
    let mut control = LooperControl::default();

    record_constant(&mut looper, &mut control, 0.5, 100);

    // Slot 0 now holds a 100-sample loop of 0.5 and auto-plays. With no live
    // input, the output is the loop scaled by the default loop volume.
    let vol = control.slots[0].volume;
    let y = looper.process(0.0);
    assert!(
        (y - 0.5 * vol).abs() < 1e-6,
        "expected {}, got {y}",
        0.5 * vol
    );

    // The state reflects a used, playing slot.
    let state = looper.state();
    assert!(state.slots[0].used && state.slots[0].playing);
    assert_eq!(state.slots[0].len_samples, 100);
}

#[test]
fn passes_live_through() {
    // With nothing recorded, the looper is a passthrough.
    let mut looper = Looper::new(SR);
    assert_eq!(looper.process(0.42), 0.42);
    assert!(!looper.is_active());
}

#[test]
fn mute_silences_the_loop() {
    let mut looper = Looper::new(SR);
    let mut control = LooperControl::default();
    record_constant(&mut looper, &mut control, 0.5, 50);

    control.slots[0].mute = true;
    looper.apply_control(&control);
    // Muted: only the live signal passes.
    assert_eq!(looper.process(0.1), 0.1);
}

#[test]
fn volume_scales_the_loop() {
    let mut looper = Looper::new(SR);
    let mut control = LooperControl::default();
    record_constant(&mut looper, &mut control, 1.0, 50);

    control.slots[0].volume = 0.25;
    looper.apply_control(&control);
    assert!((looper.process(0.0) - 0.25).abs() < 1e-6);
}

#[test]
fn delete_clears_the_slot() {
    let mut looper = Looper::new(SR);
    let mut control = LooperControl::default();
    record_constant(&mut looper, &mut control, 0.5, 50);
    assert!(looper.is_active());

    control.slots[0].delete_version += 1;
    looper.apply_control(&control);

    assert!(!looper.is_active());
    assert!(!looper.state().slots[0].used);
    assert_eq!(looper.process(0.0), 0.0);
}

#[test]
fn layers_two_loops() {
    let mut looper = Looper::new(SR);
    let mut control = LooperControl::default();
    // Full volume for a clean sum.
    for s in &mut control.slots {
        s.volume = 1.0;
    }

    record_constant(&mut looper, &mut control, 0.3, 40); // slot 0
    record_constant(&mut looper, &mut control, 0.2, 60); // slot 1

    // Both play; output sums them (plus zero live input).
    let y = looper.process(0.0);
    assert!((y - 0.5).abs() < 1e-6, "expected 0.5, got {y}");

    let state = looper.state();
    assert!(state.slots[0].playing && state.slots[1].playing);
}

#[test]
fn play_toggle_stops_and_starts() {
    let mut looper = Looper::new(SR);
    let mut control = LooperControl::default();
    control.slots[0].volume = 1.0;
    record_constant(&mut looper, &mut control, 0.5, 50);

    // Toggle play off → loop is silent.
    control.slots[0].play_version += 1;
    looper.apply_control(&control);
    assert_eq!(looper.process(0.0), 0.0);
    assert!(!looper.state().slots[0].playing);

    // Toggle back on → it plays again.
    control.slots[0].play_version += 1;
    looper.apply_control(&control);
    assert!((looper.process(0.0) - 0.5).abs() < 1e-6);
}
