//! The egui/eframe GUI: control panel, keyboard play, and theming.
//!
//! Owns the producer end of the parameter `triple_buffer` and the live audio
//! stream; the audio thread consumes the snapshots it publishes each frame.

mod app;
mod controls;
mod style;
// Public so the integration tests under `tests/` can exercise the render3d
// camera/mesh math (the rest of the GUI has no testable surface).
pub mod visuals;

use crate::audio;
use crate::dsp::stage::StageSnapshot;
use crate::looper::LooperState;
use crate::params::Params;
use crate::scope_buffer;

/// Starts audio and runs the GUI event loop. Blocks until the window closes.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let (params_tx, params_rx) = triple_buffer::triple_buffer(&Params::default());
    let (scope_tx, scope_buf) = scope_buffer::channel();
    let (looper_state_tx, looper_state_rx) = triple_buffer::triple_buffer(&LooperState::default());
    // The stage: per-shape voice snapshot GUI→audio, playhead position audio→GUI.
    let (stage_snap_tx, stage_snap_rx) = triple_buffer::triple_buffer(&StageSnapshot::default());
    let (stage_playhead_tx, stage_playhead_rx) = triple_buffer::triple_buffer(&0.0f32);

    // Start audio first; the GUI then owns the stream to keep it alive.
    let (stream, sample_rate) = audio::start(
        params_rx,
        stage_snap_rx,
        scope_tx,
        looper_state_tx,
        stage_playhead_tx,
    )?;
    let app = app::CymatikApp::new(
        params_tx,
        stage_snap_tx,
        stream,
        scope_buf,
        sample_rate,
        looper_state_rx,
        stage_playhead_rx,
    );

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]),
        // The stage viewport (Phase B) renders raw wgpu inside the egui pass.
        renderer: eframe::Renderer::Wgpu,
        // Give the egui pass a depth attachment so the stage's solid shells
        // depth-test. Must stay in sync with `render3d::DEPTH_FORMAT`
        // (egui-wgpu maps 24 bits → Depth24Plus and doesn't expose it back).
        depth_buffer: 24,
        ..Default::default()
    };
    eframe::run_native(
        "cymatik",
        options,
        Box::new(move |cc| {
            style::fonts::install(&cc.egui_ctx);
            let mut app = app;
            app.set_stage_available(visuals::render3d::init(cc));
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| format!("eframe error: {e}").into())
}
