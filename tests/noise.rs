//! White-noise integration tests.

use sound_vis::dsp::noise::Noise;

#[test]
fn stays_in_range_and_varies() {
    let mut noise = Noise::new(1);
    let mut prev = noise.tick();
    let mut changed = false;
    for _ in 0..10_000 {
        let s = noise.tick();
        assert!((-1.0..1.0).contains(&s), "out of range: {s}");
        if s != prev {
            changed = true;
        }
        prev = s;
    }
    assert!(changed, "noise did not vary");
}

#[test]
fn zero_seed_does_not_collapse() {
    let mut noise = Noise::new(0);
    // Should still produce non-constant output.
    let a = noise.tick();
    let b = noise.tick();
    assert!(a != 0.0 || b != 0.0);
}

#[test]
fn roughly_zero_mean() {
    let mut noise = Noise::new(42);
    let n = 100_000;
    let mean: f32 = (0..n).map(|_| noise.tick()).sum::<f32>() / n as f32;
    assert!(mean.abs() < 0.02, "mean too biased: {mean}");
}
