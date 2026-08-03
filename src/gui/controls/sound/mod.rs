//! The sound control panel, split into per-section modules. Each section draws
//! its own group box(es); this module orchestrates them, hosts the drone toggle,
//! and provides the shared ADSR-slider helper.
//!
//! Adding a parameter is one `knob(...)` call in the relevant section, one field
//! in `VoiceParams`, and one wire in `Voice`.

mod effects;
mod envelope;
mod filter;
mod mixer;
mod modulation;
mod oscillator;

use super::knob::knob;
use crate::dsp::config;
use crate::dsp::env::AdsrParams;
use crate::dsp::osc::Waveform;
use crate::dsp::voice::VoiceParams;
use crate::params::Params;
use eframe::egui;

/// Draws all sound controls, mutating `params` (and the drone `hold` flag).
///
/// When `shape_tone` is `Some`, a stage shape is selected: the Oscillator
/// section edits *that shape's* waveform + level (the rest of the panel keeps
/// editing the live voice / stage-wide effects). See [`oscillator::show`].
pub(super) fn ui(
    ui: &mut egui::Ui,
    params: &mut Params,
    hold: &mut bool,
    shape_tone: Option<(&mut Waveform, &mut f32)>,
) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        if shape_tone.is_some() {
            ui.weak("▸ a shape is selected — Oscillator edits it. Deselect for the live voice.");
        }

        // Reset every sound parameter to its default.
        if ui
            .button("↺ Reset controls")
            .on_hover_text("Reset all sound controls to their defaults.")
            .clicked()
        {
            params.voice = VoiceParams::default();
        }

        let v = &mut params.voice;
        oscillator::show(ui, v, shape_tone);
        filter::show(ui, v);
        envelope::show(ui, v);
        effects::show(ui, v);
        modulation::show(ui, v);
        mixer::show(ui, v);

        ui.add_space(6.0);
        ui.separator();
        // Toggling drone on counts as a note-on.
        if ui
            .checkbox(hold, "Hold (drone)")
            .on_hover_text("Keep the gate open with no key held — drone at the current pitch.")
            .changed()
            && *hold
        {
            params.trigger += 1;
        }
    });
}

/// Draws the four A/D/S/R sliders for an envelope, resetting to `defaults`.
fn adsr_knobs(ui: &mut egui::Ui, adsr: &mut AdsrParams, defaults: AdsrParams) {
    knob("Attack", &mut adsr.attack, 0.0..=config::ATTACK_MAX_S)
        .default(defaults.attack)
        .decimals(3)
        .suffix(" s")
        .hint("Time to rise to the peak on note-on.")
        .show(ui);
    knob("Decay", &mut adsr.decay, 0.0..=config::DECAY_MAX_S)
        .default(defaults.decay)
        .decimals(3)
        .suffix(" s")
        .hint("Time to fall from the peak to the sustain level.")
        .show(ui);
    knob("Sustain", &mut adsr.sustain, 0.0..=1.0)
        .default(defaults.sustain)
        .hint("Held level while a key is down.")
        .show(ui);
    knob("Release", &mut adsr.release, 0.0..=config::RELEASE_MAX_S)
        .default(defaults.release)
        .decimals(3)
        .suffix(" s")
        .hint("Time to fade out after note-off.")
        .show(ui);
}
