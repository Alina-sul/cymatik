//! Master output controls.

use super::super::knob::{group, knob};
use crate::dsp::config;
use crate::dsp::voice::VoiceParams;
use eframe::egui;

/// Draws the Master group.
pub(super) fn show(ui: &mut egui::Ui, v: &mut VoiceParams) {
    group(ui, "Master", |ui| {
        knob(
            "Volume",
            &mut v.master,
            config::LEVEL_MIN..=config::LEVEL_MAX,
        )
        .default(config::DEFAULT_MASTER)
        .hint("Overall output level.")
        .show(ui);
    });
}
