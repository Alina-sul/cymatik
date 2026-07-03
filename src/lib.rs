//! cymatik — native macOS synthesizer + sound visualizer.
//!
//! The crate is split into a library (this) and a thin binary (`main.rs`). The
//! library holds everything: the hand-written DSP (`dsp`), the parameter
//! snapshot (`params`), the audio output (`audio`), the analysis (`measure`)
//! and audio→GUI sample transport (`scope_buffer`), and the egui GUI (`gui`).
//! Keeping it in a library lets the DSP be exercised by the integration tests
//! under `tests/`.

pub mod audio;
pub mod colormap;
pub mod dsp;
pub mod edge;
pub mod gui;
pub mod looper;
pub mod measure;
pub mod params;
pub mod scope_buffer;

/// Starts audio and runs the GUI until the window closes.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    gui::run()
}
