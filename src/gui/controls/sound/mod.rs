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

use super::knob::{group, knob};
use crate::dsp::config;
use crate::dsp::env::AdsrParams;
use crate::dsp::voice::VoiceParams;
use crate::gui::visuals::render3d::mesh;
use crate::gui::visuals::render3d::scene::{HALF_RANGE, Shape};
use crate::params::Params;
use eframe::egui;

/// Draws all sound controls, mutating `params` (and the drone `hold` flag).
///
/// When `shape` is `Some`, a stage shape is selected: the panel leads with the
/// shape's **size** (synced both ways with ⌥-drag resizing in the viewport)
/// and the **whole** sound panel (oscillator, filter, envelope, effects, …)
/// edits *that shape's* voice. The drone toggle stays live-voice-only.
pub(super) fn ui(
    ui: &mut egui::Ui,
    params: &mut Params,
    hold: &mut bool,
    shape: Option<&mut Shape>,
) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        let mut shape = shape;
        let editing_shape = shape.is_some();

        if editing_shape {
            ui.weak("▸ editing the selected shape. Click empty space for the live voice.");
        }
        if let Some(shape) = shape.as_deref_mut() {
            shape_size(ui, shape);
        }

        // The voice the panel edits: the selected shape's, or the live voice.
        let v = match shape {
            Some(shape) => &mut shape.voice,
            None => &mut params.voice,
        };

        // Reset every parameter of the edited voice to its default.
        if ui
            .button("↺ Reset controls")
            .on_hover_text("Reset the edited voice to its defaults.")
            .clicked()
        {
            *v = VoiceParams::default();
        }

        oscillator::show(ui, v, editing_shape);
        filter::show(ui, v);
        envelope::show(ui, v);
        effects::show(ui, v);
        modulation::show(ui, v);
        mixer::show(ui, v);

        // The drone toggle plays the live voice; hide it while editing a shape.
        if !editing_shape {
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
        }
    });
}

/// The selected shape's size, as full extents. Bound to the same `shape.half`
/// the viewport's ⌥-drag resize edits, so slider and mouse stay in sync.
fn shape_size(ui: &mut egui::Ui, shape: &mut Shape) {
    group(ui, "Shape · size", |ui| {
        for (label, half, max, hint) in [
            (
                "Length",
                &mut shape.half.x,
                mesh::HALF_X,
                "How long the note plays — its span across the loop.",
            ),
            (
                "Height",
                &mut shape.half.y,
                mesh::HALF_Y,
                "Pitch span — taller covers more semitones at once.",
            ),
            (
                "Depth",
                &mut shape.half.z,
                mesh::HALF_Z,
                "Depth on the stage.",
            ),
        ] {
            let mut size = *half * 2.0;
            ui.push_id(label, |ui| {
                knob(label, &mut size, HALF_RANGE.0 * 2.0..=max * 2.0)
                    .hint(hint)
                    .show(ui);
            });
            *half = size * 0.5;
        }
        shape.clamp_to_stage();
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
