//! Amplitude envelope controls (ADSR + presets).

use super::super::knob::group;
use super::adsr_knobs;
use crate::dsp::config::ENV_PRESETS;
use crate::dsp::env::AdsrParams;
use crate::dsp::voice::VoiceParams;
use eframe::egui;

/// Draws the Envelope group.
pub(super) fn show(ui: &mut egui::Ui, v: &mut VoiceParams) {
    group(ui, "Envelope", |ui| {
        adsr_knobs(ui, &mut v.adsr, AdsrParams::default());
        ui.horizontal(|ui| {
            ui.label("Presets:");
            for (name, preset) in ENV_PRESETS {
                if ui.button(name).clicked() {
                    v.adsr = preset;
                }
            }
        });
    });
}
