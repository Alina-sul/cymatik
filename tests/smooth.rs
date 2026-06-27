//! Parameter-smoother integration tests.

use sound_vis::dsp::smooth::Smoother;

const SR: f32 = 48_000.0;

#[test]
fn converges_to_target() {
    let mut s = Smoother::new(SR, 0.01, 0.0);
    // After several time constants it should be very close to the target.
    let mut value = 0.0;
    for _ in 0..(SR as usize / 10) {
        value = s.tick(1.0);
    }
    assert!((value - 1.0).abs() < 1e-3, "did not converge: {value}");
}

#[test]
fn moves_monotonically_and_never_overshoots() {
    let mut s = Smoother::new(SR, 0.02, 0.0);
    let mut prev = 0.0;
    for _ in 0..(SR as usize / 20) {
        let v = s.tick(1.0);
        assert!(v >= prev, "not monotonic: {v} < {prev}");
        assert!(v <= 1.0, "overshot target: {v}");
        prev = v;
    }
}

#[test]
fn reset_snaps_without_slew() {
    let mut s = Smoother::new(SR, 0.05, 0.0);
    s.reset(0.5);
    // First tick at the same target should stay put (no ramp from 0).
    assert!((s.tick(0.5) - 0.5).abs() < 1e-6);
}

#[test]
fn zero_time_disables_smoothing() {
    let mut s = Smoother::new(SR, 0.0, 0.0);
    // With no smoothing, the first tick jumps straight to the target.
    assert_eq!(s.tick(0.8), 0.8);
}
