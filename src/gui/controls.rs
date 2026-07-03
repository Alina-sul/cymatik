//! The control panel: every implemented parameter as a slider (with an editable
//! numeric field, accent-filled track, tooltip, and double-click-to-reset) plus
//! selectors, grouped by module. Adding a parameter is one `Knob` here, one
//! field in `VoiceParams`, and one wire in `Voice`.

use crate::dsp::config::{self, ENV_PRESETS};
use crate::dsp::filter::FilterType;
use crate::dsp::lfo::LfoTarget;
use crate::dsp::osc::Waveform;
use crate::dsp::voice::VoiceParams;
use crate::params::Params;
use eframe::egui::{self, RichText};

/// A single slider's specification.
struct Knob<'a> {
    label: &'a str,
    value: &'a mut f32,
    min: f32,
    max: f32,
    default: f32,
    decimals: usize,
    suffix: &'a str,
    /// Log scale for frequency-like ranges spanning many octaves.
    log: bool,
    hint: &'a str,
}

/// Draws all controls, mutating `params` (and the drone `hold` flag) in place.
pub fn ui(ui: &mut egui::Ui, params: &mut Params, hold: &mut bool) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        voice_controls(ui, &mut params.voice);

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

/// Draws the per-module sound controls.
fn voice_controls(ui: &mut egui::Ui, v: &mut VoiceParams) {
    group(ui, "Oscillator", |ui| {
        waveform_selector(ui, &mut v.waveform);
        knob(
            ui,
            Knob {
                label: "Frequency",
                value: &mut v.freq_hz,
                min: config::FREQ_MIN_HZ,
                max: config::FREQ_MAX_HZ,
                default: config::DEFAULT_FREQ_HZ,
                decimals: 0,
                suffix: " Hz",
                log: true,
                hint: "Oscillator pitch. The keyboard overrides this while a note is held.",
            },
        );
        knob(
            ui,
            Knob {
                label: "Detune",
                value: &mut v.detune_cents,
                min: config::DETUNE_MIN_CENTS,
                max: config::DETUNE_MAX_CENTS,
                default: config::DEFAULT_DETUNE_CENTS,
                decimals: 0,
                suffix: " ¢",
                log: false,
                hint: "Fine pitch offset in cents (100 ¢ = one semitone).",
            },
        );
        knob(
            ui,
            Knob {
                label: "Level",
                value: &mut v.osc_level,
                min: config::LEVEL_MIN,
                max: config::LEVEL_MAX,
                default: config::DEFAULT_OSC_LEVEL,
                decimals: 2,
                suffix: "",
                log: false,
                hint: "Oscillator volume.",
            },
        );
    });

    group(ui, "Noise", |ui| {
        knob(
            ui,
            Knob {
                label: "Level",
                value: &mut v.noise_level,
                min: config::LEVEL_MIN,
                max: config::LEVEL_MAX,
                default: config::DEFAULT_NOISE_LEVEL,
                decimals: 2,
                suffix: "",
                log: false,
                hint: "White-noise amount mixed in with the oscillator.",
            },
        );
    });

    group(ui, "Filter", |ui| {
        filter_selector(ui, &mut v.filter_type);
        knob(
            ui,
            Knob {
                label: "Cutoff",
                value: &mut v.cutoff_hz,
                min: config::CUTOFF_MIN_HZ,
                max: config::CUTOFF_MAX_HZ,
                default: config::DEFAULT_CUTOFF_HZ,
                decimals: 0,
                suffix: " Hz",
                log: true,
                hint: "Filter cutoff frequency.",
            },
        );
        knob(
            ui,
            Knob {
                label: "Resonance",
                value: &mut v.resonance,
                min: config::RESONANCE_MIN,
                max: config::RESONANCE_MAX,
                default: config::DEFAULT_RESONANCE,
                decimals: 2,
                suffix: "",
                log: false,
                hint: "Resonance (Q) — emphasis around the cutoff.",
            },
        );
    });

    group(ui, "Filter Env", |ui| {
        knob(
            ui,
            Knob {
                label: "Amount",
                value: &mut v.filter_env_amount,
                min: config::FILTER_ENV_AMOUNT_MIN,
                max: config::FILTER_ENV_AMOUNT_MAX,
                default: config::DEFAULT_FILTER_ENV_AMOUNT,
                decimals: 2,
                suffix: " oct",
                log: false,
                hint: "How far the envelope sweeps the cutoff (± octaves; 0 = off).",
            },
        );
        knob(
            ui,
            Knob {
                label: "Attack",
                value: &mut v.filter_env.attack,
                min: 0.0,
                max: config::ATTACK_MAX_S,
                default: config::DEFAULT_FILTER_ENV_ATTACK_S,
                decimals: 3,
                suffix: " s",
                log: false,
                hint: "Filter-envelope attack.",
            },
        );
        knob(
            ui,
            Knob {
                label: "Decay",
                value: &mut v.filter_env.decay,
                min: 0.0,
                max: config::DECAY_MAX_S,
                default: config::DEFAULT_FILTER_ENV_DECAY_S,
                decimals: 3,
                suffix: " s",
                log: false,
                hint: "Filter-envelope decay to its sustain level.",
            },
        );
        knob(
            ui,
            Knob {
                label: "Sustain",
                value: &mut v.filter_env.sustain,
                min: 0.0,
                max: 1.0,
                default: config::DEFAULT_FILTER_ENV_SUSTAIN,
                decimals: 2,
                suffix: "",
                log: false,
                hint: "Filter-envelope held level while a key is down.",
            },
        );
        knob(
            ui,
            Knob {
                label: "Release",
                value: &mut v.filter_env.release,
                min: 0.0,
                max: config::RELEASE_MAX_S,
                default: config::DEFAULT_FILTER_ENV_RELEASE_S,
                decimals: 3,
                suffix: " s",
                log: false,
                hint: "Filter-envelope release after note-off.",
            },
        );
    });

    group(ui, "Envelope", |ui| {
        knob(
            ui,
            Knob {
                label: "Attack",
                value: &mut v.adsr.attack,
                min: 0.0,
                max: config::ATTACK_MAX_S,
                default: config::DEFAULT_ATTACK_S,
                decimals: 3,
                suffix: " s",
                log: false,
                hint: "Time to rise to full level on note-on.",
            },
        );
        knob(
            ui,
            Knob {
                label: "Decay",
                value: &mut v.adsr.decay,
                min: 0.0,
                max: config::DECAY_MAX_S,
                default: config::DEFAULT_DECAY_S,
                decimals: 3,
                suffix: " s",
                log: false,
                hint: "Time to fall from peak to the sustain level.",
            },
        );
        knob(
            ui,
            Knob {
                label: "Sustain",
                value: &mut v.adsr.sustain,
                min: 0.0,
                max: 1.0,
                default: config::DEFAULT_SUSTAIN,
                decimals: 2,
                suffix: "",
                log: false,
                hint: "Held level while a note is down.",
            },
        );
        knob(
            ui,
            Knob {
                label: "Release",
                value: &mut v.adsr.release,
                min: 0.0,
                max: config::RELEASE_MAX_S,
                default: config::DEFAULT_RELEASE_S,
                decimals: 3,
                suffix: " s",
                log: false,
                hint: "Time to fade out after note-off.",
            },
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

    group(ui, "Drive", |ui| {
        knob(
            ui,
            Knob {
                label: "Amount",
                value: &mut v.drive,
                min: 0.0,
                max: 1.0,
                default: config::DEFAULT_DRIVE,
                decimals: 2,
                suffix: "",
                log: false,
                hint: "Waveshaper drive — adds harmonics/distortion (0 = clean).",
            },
        );
    });

    group(ui, "Delay", |ui| {
        knob(
            ui,
            Knob {
                label: "Time",
                value: &mut v.delay_time,
                min: config::DELAY_TIME_MIN_S,
                max: config::DELAY_TIME_MAX_S,
                default: config::DEFAULT_DELAY_TIME_S,
                decimals: 3,
                suffix: " s",
                log: false,
                hint: "Delay time between echoes.",
            },
        );
        knob(
            ui,
            Knob {
                label: "Feedback",
                value: &mut v.delay_feedback,
                min: 0.0,
                max: config::DELAY_FEEDBACK_MAX,
                default: config::DEFAULT_DELAY_FEEDBACK,
                decimals: 2,
                suffix: "",
                log: false,
                hint: "How much of each echo feeds back — more = longer tail.",
            },
        );
        knob(
            ui,
            Knob {
                label: "Mix",
                value: &mut v.delay_mix,
                min: config::LEVEL_MIN,
                max: config::LEVEL_MAX,
                default: config::DEFAULT_DELAY_MIX,
                decimals: 2,
                suffix: "",
                log: false,
                hint: "Dry/wet balance (0 = no delay heard).",
            },
        );
    });

    group(ui, "LFO", |ui| {
        lfo_target_selector(ui, &mut v.lfo_target);
        knob(
            ui,
            Knob {
                label: "Rate",
                value: &mut v.lfo_rate,
                min: config::LFO_RATE_MIN_HZ,
                max: config::LFO_RATE_MAX_HZ,
                default: config::DEFAULT_LFO_RATE_HZ,
                decimals: 2,
                suffix: " Hz",
                log: true,
                hint: "How fast the LFO oscillates.",
            },
        );
        knob(
            ui,
            Knob {
                label: "Depth",
                value: &mut v.lfo_depth,
                min: 0.0,
                max: 1.0,
                default: config::DEFAULT_LFO_DEPTH,
                decimals: 2,
                suffix: "",
                log: false,
                hint: "How strongly the LFO modulates its target.",
            },
        );
    });

    group(ui, "Master", |ui| {
        knob(
            ui,
            Knob {
                label: "Volume",
                value: &mut v.master,
                min: config::LEVEL_MIN,
                max: config::LEVEL_MAX,
                default: config::DEFAULT_MASTER,
                decimals: 2,
                suffix: "",
                log: false,
                hint: "Overall output level.",
            },
        );
    });
}

/// A titled group box with an accent-colored header.
fn group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(4.0);
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        let accent = ui.visuals().hyperlink_color;
        ui.label(RichText::new(title).strong().color(accent));
        ui.add_space(2.0);
        add(ui);
    });
}

/// Draws one slider from its [`Knob`] spec: accent-filled track, value field
/// with the right precision, a hover tooltip, and double-click-to-reset.
fn knob(ui: &mut egui::Ui, k: Knob) {
    let mut slider = egui::Slider::new(k.value, k.min..=k.max)
        .text(k.label)
        .suffix(k.suffix)
        .max_decimals(k.decimals)
        .trailing_fill(true);
    if k.log {
        slider = slider.logarithmic(true);
    }
    let response = ui.add(slider).on_hover_text(k.hint);
    if response.double_clicked() {
        *k.value = k.default;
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
        ] {
            ui.selectable_value(waveform, w, label);
        }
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
