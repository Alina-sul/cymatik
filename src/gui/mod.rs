//! The egui/eframe GUI: control panel, keyboard play, and theming.
//!
//! Owns the producer end of the parameter `triple_buffer` and the live audio
//! stream; the audio thread consumes the snapshots it publishes each frame.

mod app;
mod controls;
mod fonts;
mod keyboard;
mod theme;
mod view;

use crate::audio;
use crate::params::Params;

/// Starts audio and runs the GUI event loop. Blocks until the window closes.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let (params_tx, params_rx) = triple_buffer::triple_buffer(&Params::default());

    // Start audio first; the GUI then owns the stream to keep it alive.
    let stream = audio::start(params_rx)?;
    let app = app::SoundVisApp::new(params_tx, stream);

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]),
        ..Default::default()
    };
    eframe::run_native(
        "sound-vis",
        options,
        Box::new(move |cc| {
            fonts::install(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| format!("eframe error: {e}").into())
}
