//! Hand-written DSP primitives.
//!
//! Everything here is pure, sample-rate-parameterized, and unit-testable in
//! isolation from the audio device and GUI. No module in `dsp/` allocates or
//! locks, so all of it is safe to drive from the real-time audio callback.

pub mod env;
pub mod filter;
pub mod noise;
pub mod osc;
pub mod voice;
