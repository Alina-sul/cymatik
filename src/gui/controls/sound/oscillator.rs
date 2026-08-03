//! Oscillator and noise controls.

use super::super::knob::{group, knob};
use crate::dsp::config;
use crate::dsp::osc::Waveform;
use crate::dsp::voice::VoiceParams;
use eframe::egui;

/// Draws the Oscillator and Noise groups.
///
/// When `shape_tone` is `Some`, a stage shape is selected: the Oscillator group
/// shows only its Waveform + Level (which edit that shape), and the Noise group
/// and pitch controls — which don't apply to a shape — are hidden.
pub(super) fn show(
    ui: &mut egui::Ui,
    v: &mut VoiceParams,
    shape_tone: Option<(&mut Waveform, &mut f32)>,
) {
    if let Some((waveform, level)) = shape_tone {
        group(ui, "Oscillator · selected shape", |ui| {
            waveform_selector(ui, waveform);
            knob("Level", level, config::LEVEL_MIN..=config::LEVEL_MAX)
                .default(1.0)
                .hint("The selected shape's volume in the mix.")
                .show(ui);
        });
        return;
    }

    group(ui, "Oscillator", |ui| {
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
        knob(
            "Level",
            &mut v.osc_level,
            config::LEVEL_MIN..=config::LEVEL_MAX,
        )
        .default(config::DEFAULT_OSC_LEVEL)
        .hint("Oscillator volume.")
        .show(ui);
    });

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
