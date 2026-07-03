//! Filter controls.

use super::super::knob::{group, knob};
use crate::dsp::config;
use crate::dsp::filter::FilterType;
use crate::dsp::voice::VoiceParams;
use eframe::egui;

/// Draws the Filter group.
pub(super) fn show(ui: &mut egui::Ui, v: &mut VoiceParams) {
    group(ui, "Filter", |ui| {
        filter_selector(ui, &mut v.filter_type);
        knob(
            "Cutoff",
            &mut v.cutoff_hz,
            config::CUTOFF_MIN_HZ..=config::CUTOFF_MAX_HZ,
        )
        .default(config::DEFAULT_CUTOFF_HZ)
        .decimals(0)
        .suffix(" Hz")
        .log()
        .hint("Filter cutoff frequency.")
        .show(ui);
        knob(
            "Resonance",
            &mut v.resonance,
            config::RESONANCE_MIN..=config::RESONANCE_MAX,
        )
        .default(config::DEFAULT_RESONANCE)
        .hint("Resonance (Q) — emphasis around the cutoff.")
        .show(ui);
    });
}

fn filter_selector(ui: &mut egui::Ui, filter_type: &mut FilterType) {
    ui.horizontal(|ui| {
        ui.label("Type");
        for (f, label) in [
            (FilterType::Low, "Low"),
            (FilterType::High, "High"),
            (FilterType::Band, "Band"),
        ] {
            ui.selectable_value(filter_type, f, label);
        }
    });
}
