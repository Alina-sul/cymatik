//! sound-vis — native macOS synthesizer + sound visualizer.
//!
//! The crate is split into a library (this) and a thin binary (`main.rs`). The
//! library holds everything: the hand-written DSP (`dsp`), the lock-free
//! parameter transport (`params`), the audio output (`audio`), and the keyboard
//! input (`input`). Keeping it in a library lets the DSP be exercised by the
//! integration tests under `tests/`.

pub mod audio;
pub mod dsp;
pub mod input;
pub mod params;

use params::SharedParams;
use std::sync::Arc;

/// Builds the shared state, starts the audio stream, and runs the keyboard loop
/// until the user quits. The audio stream is held alive for the session and
/// torn down (stopping audio) when this function returns.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let shared = Arc::new(SharedParams::default());

    // The stream must outlive the input loop; hold it here.
    let _stream = audio::start(Arc::clone(&shared))?;

    input::run(Arc::clone(&shared))?;
    Ok(())
}
