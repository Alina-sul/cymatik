//! Oscillator and noise controls.

use super::super::knob::{group, knob};
use crate::dsp::config;
use crate::dsp::osc::Waveform;
use crate::dsp::voice::VoiceParams;
use eframe::egui;

/// Draws the Oscillator and Noise groups.
///
/// When `editing_shape` is true a stage shape is selected: its tone comes from
/// its **Form** (the roughness/silhouette), so the waveform selector, the pitch
/// controls (pitch is the shape's height), and the Noise group are all hidden.
pub(super) fn show(ui: &mut egui::Ui, v: &mut VoiceParams, editing_shape: bool) {
    group(ui, "Oscillator", |ui| {
        // A shape's tone is its Form (roughness); the live voice picks a
        // waveform and a pitch. Both hidden while editing a shape.
        if !editing_shape {
            waveform_selector(ui, &mut v.waveform);
            knob(
                "Frequency",
                &mut v.freq_hz,
                config::FREQ_MIN_HZ..=config::FREQ_MAX_HZ,
            )
            .default(config::DEFAULT_FREQ_HZ)
            .decimals(0)
            .suffix(" Hz")
            .log()
            .hint("Oscillator pitch. The keyboard overrides this while a note is held.")
            .show(ui);
            knob(
                "Detune",
                &mut v.detune_cents,
                config::DETUNE_MIN_CENTS..=config::DETUNE_MAX_CENTS,
            )
            .default(config::DEFAULT_DETUNE_CENTS)
            .decimals(0)
            .suffix(" ¢")
            .hint("Fine pitch offset in cents (100 ¢ = one semitone).")
            .show(ui);
        }
        knob(
            "Level",
            &mut v.osc_level,
            config::LEVEL_MIN..=config::LEVEL_MAX,
        )
        .default(config::DEFAULT_OSC_LEVEL)
        .hint("Oscillator volume.")
        .show(ui);
    });

    if !editing_shape {
        group(ui, "Noise", |ui| {
            knob(
                "Level",
                &mut v.noise_level,
                config::LEVEL_MIN..=config::LEVEL_MAX,
            )
            .default(config::DEFAULT_NOISE_LEVEL)
            .hint("White-noise amount mixed in with the oscillator.")
            .show(ui);
        });
    }
}

fn waveform_selector(ui: &mut egui::Ui, waveform: &mut Waveform) {
    ui.horizontal(|ui| {
        ui.label("Waveform");
        for (w, label) in [
            (Waveform::Sine, "Sine"),
            (Waveform::Triangle, "Triangle"),
            (Waveform::Saw, "Saw"),
            (Waveform::Square, "Square"),
            (Waveform::Wavetable, "Draw"),
        ] {
            ui.selectable_value(waveform, w, label);
        }
    });
}
