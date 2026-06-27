//! The control panel: every implemented parameter as a slider (with an editable
//! numeric field) plus selectors, grouped by module. Adding a parameter is one
//! line here, one field in `VoiceParams`, and one wire in `Voice`.

use crate::dsp::config::{self, ENV_PRESETS};
use crate::dsp::filter::FilterType;
use crate::dsp::osc::Waveform;
use crate::dsp::voice::VoiceParams;
use crate::params::Params;
use eframe::egui;

/// Draws all controls, mutating `params` (and the drone `hold` flag) in place.
pub fn ui(ui: &mut egui::Ui, params: &mut Params, hold: &mut bool) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        voice_controls(ui, &mut params.voice);

        ui.add_space(6.0);
        ui.separator();
        // Toggling drone on counts as a note-on.
        if ui.checkbox(hold, "Hold (drone)").changed() && *hold {
            params.trigger += 1;
        }
    });
}

/// Draws the per-module sound controls.
fn voice_controls(ui: &mut egui::Ui, v: &mut VoiceParams) {
    group(ui, "Oscillator", |ui| {
        waveform_selector(ui, &mut v.waveform);
        log_slider(
            ui,
            "Frequency",
            &mut v.freq_hz,
            config::FREQ_MIN_HZ,
            config::FREQ_MAX_HZ,
            " Hz",
        );
        lin_slider(
            ui,
            "Detune",
            &mut v.detune_cents,
            config::DETUNE_MIN_CENTS,
            config::DETUNE_MAX_CENTS,
            " ¢",
        );
        lin_slider(
            ui,
            "Level",
            &mut v.osc_level,
            config::LEVEL_MIN,
            config::LEVEL_MAX,
            "",
        );
    });

    group(ui, "Noise", |ui| {
        lin_slider(
            ui,
            "Level",
            &mut v.noise_level,
            config::LEVEL_MIN,
            config::LEVEL_MAX,
            "",
        );
    });

    group(ui, "Filter", |ui| {
        filter_selector(ui, &mut v.filter_type);
        log_slider(
            ui,
            "Cutoff",
            &mut v.cutoff_hz,
            config::CUTOFF_MIN_HZ,
            config::CUTOFF_MAX_HZ,
            " Hz",
        );
        lin_slider(
            ui,
            "Resonance",
            &mut v.resonance,
            config::RESONANCE_MIN,
            config::RESONANCE_MAX,
            "",
        );
    });

    group(ui, "Envelope", |ui| {
        lin_slider(
            ui,
            "Attack",
            &mut v.adsr.attack,
            0.0,
            config::ATTACK_MAX_S,
            " s",
        );
        lin_slider(
            ui,
            "Decay",
            &mut v.adsr.decay,
            0.0,
            config::DECAY_MAX_S,
            " s",
        );
        lin_slider(ui, "Sustain", &mut v.adsr.sustain, 0.0, 1.0, "");
        lin_slider(
            ui,
            "Release",
            &mut v.adsr.release,
            0.0,
            config::RELEASE_MAX_S,
            " s",
        );
        ui.horizontal(|ui| {
            ui.label("Presets:");
            for (name, preset) in ENV_PRESETS {
                if ui.button(name).clicked() {
                    v.adsr = preset;
                }
            }
        });
    });

    group(ui, "Master", |ui| {
        lin_slider(
            ui,
            "Volume",
            &mut v.master,
            config::LEVEL_MIN,
            config::LEVEL_MAX,
            "",
        );
    });
}

/// A titled group box.
fn group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(4.0);
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.strong(title);
        add(ui);
    });
}

/// A linear slider with a label, range, and value suffix.
fn lin_slider(ui: &mut egui::Ui, label: &str, value: &mut f32, min: f32, max: f32, suffix: &str) {
    ui.add(
        egui::Slider::new(value, min..=max)
            .text(label)
            .suffix(suffix),
    );
}

/// A logarithmic slider, for frequency-like ranges spanning many octaves.
fn log_slider(ui: &mut egui::Ui, label: &str, value: &mut f32, min: f32, max: f32, suffix: &str) {
    ui.add(
        egui::Slider::new(value, min..=max)
            .text(label)
            .suffix(suffix)
            .logarithmic(true),
    );
}

fn waveform_selector(ui: &mut egui::Ui, waveform: &mut Waveform) {
    ui.horizontal(|ui| {
        ui.label("Waveform");
        for w in [
            Waveform::Sine,
            Waveform::Triangle,
            Waveform::Saw,
            Waveform::Square,
        ] {
            ui.selectable_value(waveform, w, format!("{w:?}"));
        }
    });
}

fn filter_selector(ui: &mut egui::Ui, filter_type: &mut FilterType) {
    ui.horizontal(|ui| {
        ui.label("Type");
        for f in [FilterType::Low, FilterType::High, FilterType::Band] {
            ui.selectable_value(filter_type, f, format!("{f:?}"));
        }
    });
}
