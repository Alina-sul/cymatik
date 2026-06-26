//! sound-vis — entry point.
//!
//! Native macOS synthesizer + sound visualizer. This file stays a thin shell:
//! it parses arguments, wires the pieces together, and reports errors. All real
//! logic lives in dedicated modules (`audio`, and later `dsp`, `gui`, ...).
//!
//! Run: `cargo run --release [seconds]` (Phase 0 test tone, default 3.0).

mod audio;

fn main() {
    let secs: f32 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(3.0);

    if let Err(err) = audio::play_test_tone(secs) {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}
