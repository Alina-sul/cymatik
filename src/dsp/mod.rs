//! Hand-written DSP primitives.
//!
//! Everything here is pure, sample-rate-parameterized, and unit-testable in
//! isolation from the audio device and GUI. No module in `dsp/` allocates or
//! locks, so all of it is safe to drive from the real-time audio callback.
//!
//! See `README.md` in this directory for an overview of each primitive. Tests
//! live under the crate's top-level `tests/` directory.

pub mod config;
pub mod env;
pub mod filter;
pub mod noise;
pub mod osc;
pub mod pitch;
pub mod smooth;
pub mod voice;
