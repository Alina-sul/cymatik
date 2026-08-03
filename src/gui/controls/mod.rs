//! The right column: the looper mixer, the playing keys, and the sound controls.
//!
//! Splits by responsibility: `knob` (reusable slider builder), `sound` (the
//! voice-parameter groups), `keyboard` (computer keys + on-screen piano), and
//! `looper` (the mixer). `keyboard` is public so the app can drive key input
//! from its main update loop.

pub mod keyboard;
mod knob;
mod looper;
mod sound;

use crate::dsp::osc::Waveform;
use crate::looper::LooperState;
use crate::params::Params;
use eframe::egui;

/// Draws the right column — looper, keys, and sound controls — mutating `params`
/// (and the drone `hold` flag). When `shape_tone` is `Some`, a stage shape is
/// selected and the Oscillator section edits its waveform + level. Returns the
/// piano note held by the pointer this frame, if any.
pub fn right_column(
    ui: &mut egui::Ui,
    params: &mut Params,
    hold: &mut bool,
    looper_state: &LooperState,
    sample_rate: f32,
    shape_tone: Option<(&mut Waveform, &mut f32)>,
) -> Option<u8> {
    looper::ui(ui, &mut params.looper, looper_state, sample_rate);
    ui.add_space(6.0);
    ui.separator();

    ui.strong("keys");
    ui.monospace("lower  Z S X D C V G B H N J M");
    ui.monospace("upper  Q W E R T Y U");
    ui.add_space(6.0);
    let mouse_note = keyboard::piano(ui);
    ui.add_space(6.0);
    ui.separator();

    sound::ui(ui, params, hold, shape_tone);
    mouse_note
}
