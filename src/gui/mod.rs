//! The egui/eframe GUI: control panel, keyboard play, and theming.
//!
//! Owns the producer end of the parameter `triple_buffer` and the live audio
//! stream; the audio thread consumes the snapshots it publishes each frame.

mod app;
mod controls;
mod style;
mod visuals;

use crate::audio;
use crate::looper::LooperState;
use crate::params::Params;
use crate::scope_buffer;

/// Starts audio and runs the GUI event loop. Blocks until the window closes.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let (params_tx, params_rx) = triple_buffer::triple_buffer(&Params::default());
    let (scope_tx, scope_buf) = scope_buffer::channel();
    let (looper_state_tx, looper_state_rx) = triple_buffer::triple_buffer(&LooperState::default());

    // Start audio first; the GUI then owns the stream to keep it alive.
    let (stream, sample_rate) = audio::start(params_rx, scope_tx, looper_state_tx)?;

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]),
        // The 3D viewport (Phase 7) renders through egui's wgpu pass.
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "cymatik",
        options,
        Box::new(move |cc| {
            style::fonts::install(&cc.egui_ctx);
            // Build the 3D pipeline when the wgpu backend is available.
            let has_3d = match cc.wgpu_render_state.as_ref() {
                Some(render_state) => {
                    visuals::render3d::init(render_state);
                    true
                }
                None => false,
            };
            let app = app::CymatikApp::new(
                params_tx,
                stream,
                scope_buf,
                sample_rate,
                looper_state_rx,
                has_3d,
            );
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| format!("eframe error: {e}").into())
}
