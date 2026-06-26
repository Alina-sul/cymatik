//! sound-vis — entry point.
//!
//! Native macOS synthesizer + sound visualizer. This file stays a thin shell:
//! it builds the shared state, starts the audio stream, and runs the keyboard
//! loop. All real logic lives in dedicated modules (`audio`, `dsp`, `input`,
//! `params`, and later `gui`).

mod audio;
mod dsp;
mod input;
mod params;

use params::SharedParams;
use std::sync::Arc;

fn main() {
    let shared = Arc::new(SharedParams::default());

    // The stream must stay alive for the duration of the session; hold it here.
    let _stream = match audio::start(Arc::clone(&shared)) {
        Ok(stream) => stream,
        Err(err) => {
            eprintln!("error: failed to start audio: {err}");
            std::process::exit(1);
        }
    };

    if let Err(err) = input::run(Arc::clone(&shared)) {
        eprintln!("error: keyboard input failed: {err}");
        std::process::exit(1);
    }
}
