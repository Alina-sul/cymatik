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
use crate::dsp::form::{Primitive, SCULPT_RELAX};
use crate::dsp::voice::VoiceParams;
use crate::gui::visuals::render3d::scene::Shape;
use crate::params::Params;
use eframe::egui;

/// Draws all sound controls, mutating `params` (and the drone `hold` flag).
///
/// When `shape` is `Some`, a stage shape is selected and the **whole** panel
/// (oscillator, filter, envelope, effects, …) edits *that shape's* voice.
/// There is no separate geometry UI: the controls and the form are coupled —
/// stretching the envelope re-lengths the shape on stage (and ⌥-drag resizing
/// the shape scales its envelope back). The drone toggle stays live-voice-only.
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
        // The form's outline is the shape's tone: roughness shapes the wave.
        if let Some(shape) = shape.as_deref_mut() {
            form_group(ui, shape);
        }

        // Envelope total before edits, for the envelope → length coupling.
        let pre_env = shape.as_deref().map(|s| adsr_total(&s.voice.adsr));

        let reset;
        {
            // The voice the panel edits: the selected shape's, or the live voice.
            let v = match shape.as_deref_mut() {
                Some(shape) => &mut shape.voice,
                None => &mut params.voice,
            };

            // Reset every parameter of the edited voice to its default.
            reset = ui
                .button("↺ Reset controls")
                .on_hover_text("Reset the edited voice to its defaults.")
                .clicked();
            if reset {
                *v = VoiceParams::default();
            }

            oscillator::show(ui, v, editing_shape);
            filter::show(ui, v);
            envelope::show(ui, v);
            effects::show(ui, v);
            modulation::show(ui, v);
            mixer::show(ui, v);
        }

        // A reset wipes the voice's waveform to the default sine — rebuild the
        // shape's wavetable from its form so sound and surface reset together.
        if reset && let Some(shape) = shape.as_deref_mut() {
            shape.refresh_wave();
        }

        // Envelope ⇄ geometry: if the envelope times changed, re-length the
        // shape proportionally — a slower note is a longer form.
        if let Some(shape) = shape
            && let Some(pre) = pre_env
        {
            let post = adsr_total(&shape.voice.adsr);
            if pre > 1e-4 && (post - pre).abs() > 1e-6 {
                shape.half.x *= post / pre;
                shape.clamp_to_stage();
            }
        }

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

/// The summed time-domain extent of an envelope (attack + decay + release).
fn adsr_total(a: &AdsrParams) -> f32 {
    a.attack + a.decay + a.release
}

/// The selected shape's **Form**: its primitive (base timbre family) and a
/// roughness slider that textures it (round = pure, spiky = bright/harsh).
/// Regenerates the wavetable only on change.
fn form_group(ui: &mut egui::Ui, shape: &mut Shape) {
    group(ui, "Form", |ui| {
        ui.horizontal(|ui| {
            for (label, primitive, hint) in [
                ("● orb", Primitive::Sphere, "pure, round tone"),
                ("■ box", Primitive::Box, "hollow — odd harmonics"),
                ("▲ pyramid", Primitive::Pyramid, "bright — all harmonics"),
            ] {
                if ui
                    .selectable_label(shape.primitive == primitive, label)
                    .on_hover_text(hint)
                    .clicked()
                    && shape.primitive != primitive
                {
                    shape.set_primitive(primitive);
                }
            }
        });
        let mut r = shape.roughness;
        knob("Roughness", &mut r, 0.0..=1.0)
            .hint("Smooth → jagged: a round form is a pure tone, a spiky one is bright/harsh.")
            .show(ui);
        if (r - shape.roughness).abs() > 1e-6 {
            shape.set_roughness(r);
        }
        // Relax the hand sculpt (⌘-drag bumps) toward the plain form — the
        // added harmonics fade with it. Repeated presses reach flat.
        if ui
            .add_enabled(!shape.sculpt.is_flat(), egui::Button::new("smooth"))
            .on_hover_text(
                "Relax the sculpted surface — and its overtones — toward the plain form.",
            )
            .clicked()
        {
            shape.sculpt.relax(SCULPT_RELAX);
            shape.refresh_wave();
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
