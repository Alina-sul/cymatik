//! Hand-written DSP primitives.
//!
//! Everything here is pure, sample-rate-parameterized, and unit-testable in
//! isolation from the audio device and GUI. Buffers are allocated only at
//! construction (e.g. the delay line); no module allocates or locks in its
//! per-sample processing, so all of it is safe to drive from the real-time
//! audio callback.
//!
//! See `README.md` in this directory for an overview of each primitive. Tests
//! live under the crate's top-level `tests/` directory.

pub mod config;
pub mod env;
pub mod filter;
pub mod form;
pub mod fx;
pub mod lfo;
pub mod noise;
pub mod osc;
pub mod pitch;
pub mod smooth;
pub mod stage;
pub mod voice;
