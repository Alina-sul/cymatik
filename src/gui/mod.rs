//! The egui/eframe GUI: control panel, keyboard play, and theming.
//!
//! Owns the producer end of the parameter `triple_buffer` and the live audio
//! stream; the audio thread consumes the snapshots it publishes each frame.

mod app;
mod controls;
mod fonts;
mod keyboard;
mod math_panel;
mod scope;
mod theme;
mod view;

use crate::audio;
use crate::params::Params;
use crate::scope_buffer;

/// Starts audio and runs the GUI event loop. Blocks until the window closes.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let (params_tx, params_rx) = triple_buffer::triple_buffer(&Params::default());
    let (scope_tx, scope_buf) = scope_buffer::channel();

    // Start audio first; the GUI then owns the stream to keep it alive.
    let (stream, sample_rate) = audio::start(params_rx, scope_tx)?;
    let app = app::CymatikApp::new(params_tx, stream, scope_buf, sample_rate);

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]),
        ..Default::default()
    };
    eframe::run_native(
        "cymatik",
        options,
        Box::new(move |cc| {
            fonts::install(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| format!("eframe error: {e}").into())
}
