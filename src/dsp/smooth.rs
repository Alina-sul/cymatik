//! One-pole parameter smoother.
//!
//! Slewing a control value toward its target over a few milliseconds removes the
//! clicks/zipper noise that abrupt jumps (e.g. dragging the volume slider) would
//! otherwise produce. Cheap: one multiply-add per sample.

/// A value that exponentially approaches a moving target.
pub struct Smoother {
    value: f32,
    /// Per-sample decay factor in `[0, 1)`; higher = slower (smoother).
    coeff: f32,
}

impl Smoother {
    /// Creates a smoother that reaches ~63% of a step in `time_s` seconds,
    /// starting at `initial`. A non-positive time disables smoothing.
    pub fn new(sample_rate: f32, time_s: f32, initial: f32) -> Self {
        let coeff = if time_s <= 0.0 {
            0.0
        } else {
            (-1.0 / (time_s * sample_rate)).exp()
        };
        Self {
            value: initial,
            coeff,
        }
    }

    /// Snaps the current value (no slew), e.g. to avoid a ramp on first use.
    pub fn reset(&mut self, value: f32) {
        self.value = value;
    }

    /// Advances one sample toward `target` and returns the smoothed value.
    pub fn tick(&mut self, target: f32) -> f32 {
        self.value = target + (self.value - target) * self.coeff;
        self.value
    }
}
