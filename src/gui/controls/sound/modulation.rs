//! Modulation controls: the LFO.

use super::super::knob::{group, knob};
use crate::dsp::config;
use crate::dsp::lfo::LfoTarget;
use crate::dsp::voice::VoiceParams;
use eframe::egui;

/// Draws the LFO group.
pub(super) fn show(ui: &mut egui::Ui, v: &mut VoiceParams) {
    group(ui, "LFO", |ui| {
        lfo_target_selector(ui, &mut v.lfo_target);
        knob(
            "Rate",
            &mut v.lfo_rate,
            config::LFO_RATE_MIN_HZ..=config::LFO_RATE_MAX_HZ,
        )
        .default(config::DEFAULT_LFO_RATE_HZ)
        .suffix(" Hz")
        .log()
        .hint("How fast the LFO oscillates.")
        .show(ui);
        knob("Depth", &mut v.lfo_depth, 0.0..=1.0)
            .default(config::DEFAULT_LFO_DEPTH)
            .hint("How strongly the LFO modulates its target.")
            .show(ui);
    });
}

fn lfo_target_selector(ui: &mut egui::Ui, target: &mut LfoTarget) {
    ui.horizontal(|ui| {
        ui.label("Target");
        for (t, label) in [
            (LfoTarget::Off, "Off"),
            (LfoTarget::Pitch, "Pitch"),
            (LfoTarget::Filter, "Filter"),
            (LfoTarget::Amp, "Amp"),
        ] {
            ui.selectable_value(target, t, label);
        }
    });
}
