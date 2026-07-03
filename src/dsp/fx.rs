//! Effects: a waveshaper (drive) and a delay line.
//!
//! Both are hand-written. `drive` is a stateless soft-clip that adds harmonics;
//! `Delay` owns a pre-allocated ring buffer (allocated at construction, never in
//! the audio callback) and produces echoes with feedback.

use crate::dsp::config;

/// Soft-clipping waveshaper. `amount` in `[0, 1]` sets how hard the signal is
/// pushed into a `tanh` curve; 0 passes through cleanly. The output is
/// normalized so a full-scale input stays within `[-1, 1]`.
pub fn drive(input: f32, amount: f32) -> f32 {
    if amount <= 0.0 {
        return input;
    }
    let gain = 1.0 + amount * config::DRIVE_MAX_GAIN;
    // tanh(gain·x) / tanh(gain): maps [-1,1] → [-1,1], adding odd harmonics as
    // `gain` rises.
    (gain * input).tanh() / gain.tanh()
}

/// A mono delay line with feedback and a dry/wet mix.
pub struct Delay {
    buffer: Vec<f32>,
    write: usize,
    sample_rate: f32,
}

impl Delay {
    /// Creates a delay whose maximum time is [`config::DELAY_TIME_MAX_S`]. The
    /// buffer is allocated here, once — never from the audio callback.
    pub fn new(sample_rate: f32) -> Self {
        let max_samples = (config::DELAY_TIME_MAX_S * sample_rate) as usize + 1;
        Self {
            buffer: vec![0.0; max_samples.max(1)],
            write: 0,
            sample_rate,
        }
    }

    /// Clears the delay buffer (e.g. to silence a lingering tail).
    pub fn reset(&mut self) {
        self.buffer.iter_mut().for_each(|s| *s = 0.0);
    }

    /// Processes one sample. `time_s` is the delay time, `feedback` (0–0.9) how
    /// much of the echo is fed back, and `mix` (0–1) the dry/wet balance.
    pub fn process(&mut self, input: f32, time_s: f32, feedback: f32, mix: f32) -> f32 {
        let len = self.buffer.len();
        // At least one sample of delay; never read our own write slot.
        let delay_samples = ((time_s * self.sample_rate) as usize).clamp(1, len - 1);
        let read = (self.write + len - delay_samples) % len;
        let delayed = self.buffer[read];

        // Store input plus the fed-back echo (clamped feedback keeps it stable).
        self.buffer[self.write] = input + delayed * feedback.clamp(0.0, config::DELAY_FEEDBACK_MAX);
        self.write = (self.write + 1) % len;

        input * (1.0 - mix) + delayed * mix
    }
}
