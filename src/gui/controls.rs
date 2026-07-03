//! The control panel: every implemented parameter as a slider (with an editable
//! numeric field, accent-filled track, tooltip, and double-click-to-reset) plus
//! selectors, grouped by module.
//!
//! Sliders are built with the [`knob`] builder: `knob(label, value, range)` then
//! chain only the options that differ from the defaults (decimals 2, no suffix,
//! linear), and finish with `.show(ui)`. Adding a parameter is one `knob(...)`
//! call here, one field in `VoiceParams`, and one wire in `Voice`.

use crate::dsp::config::{self, ENV_PRESETS};
use crate::dsp::env::AdsrParams;
use crate::dsp::filter::FilterType;
use crate::dsp::lfo::LfoTarget;
use crate::dsp::osc::Waveform;
use crate::dsp::voice::VoiceParams;
use crate::params::Params;
use eframe::egui::{self, RichText};
use std::ops::RangeInclusive;

/// A slider builder. Start with [`knob`], chain the non-default options, then
/// call [`Knob::show`].
struct Knob<'a> {
    label: &'a str,
    value: &'a mut f32,
    range: RangeInclusive<f32>,
    default: f32,
    decimals: usize,
    suffix: &'a str,
    log: bool,
    hint: &'a str,
}

/// Starts a slider for `value` over `range`. Defaults: reset-to-range-start,
/// 2 decimals, no suffix, linear, no tooltip — override via the chain methods.
fn knob<'a>(label: &'a str, value: &'a mut f32, range: RangeInclusive<f32>) -> Knob<'a> {
    let default = *range.start();
    Knob {
        label,
        value,
        range,
        default,
        decimals: 2,
        suffix: "",
        log: false,
        hint: "",
    }
}

impl<'a> Knob<'a> {
    /// Value restored on a double-click of the slider.
    fn default(mut self, default: f32) -> Self {
        self.default = default;
        self
    }

    fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }

    /// Log scale, for frequency-like ranges spanning many octaves.
    fn log(mut self) -> Self {
        self.log = true;
        self
    }

    fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }

    /// Draws the slider: accent-filled track, tooltip, double-click-to-reset.
    fn show(self, ui: &mut egui::Ui) {
        let mut slider = egui::Slider::new(self.value, self.range)
            .text(self.label)
            .suffix(self.suffix)
            .max_decimals(self.decimals)
            .trailing_fill(true);
        if self.log {
            slider = slider.logarithmic(true);
        }
        if ui.add(slider).on_hover_text(self.hint).double_clicked() {
            *self.value = self.default;
        }
    }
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
    let level = || config::LEVEL_MIN..=config::LEVEL_MAX;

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
        knob("Level", &mut v.osc_level, level())
            .default(config::DEFAULT_OSC_LEVEL)
            .hint("Oscillator volume.")
            .show(ui);
    });

    group(ui, "Noise", |ui| {
        knob("Level", &mut v.noise_level, level())
            .default(config::DEFAULT_NOISE_LEVEL)
            .hint("White-noise amount mixed in with the oscillator.")
            .show(ui);
    });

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

    group(ui, "Filter Env", |ui| {
        knob(
            "Amount",
            &mut v.filter_env_amount,
            config::FILTER_ENV_AMOUNT_MIN..=config::FILTER_ENV_AMOUNT_MAX,
        )
        .default(config::DEFAULT_FILTER_ENV_AMOUNT)
        .suffix(" oct")
        .hint("How far the envelope sweeps the cutoff (± octaves; 0 = off).")
        .show(ui);
        adsr_knobs(ui, &mut v.filter_env, filter_env_defaults());
    });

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

    group(ui, "Drive", |ui| {
        knob("Amount", &mut v.drive, 0.0..=1.0)
            .default(config::DEFAULT_DRIVE)
            .hint("Waveshaper drive — adds harmonics/distortion (0 = clean).")
            .show(ui);
    });

    group(ui, "Delay", |ui| {
        knob(
            "Time",
            &mut v.delay_time,
            config::DELAY_TIME_MIN_S..=config::DELAY_TIME_MAX_S,
        )
        .default(config::DEFAULT_DELAY_TIME_S)
        .decimals(3)
        .suffix(" s")
        .hint("Delay time between echoes.")
        .show(ui);
        knob(
            "Feedback",
            &mut v.delay_feedback,
            0.0..=config::DELAY_FEEDBACK_MAX,
        )
        .default(config::DEFAULT_DELAY_FEEDBACK)
        .hint("How much of each echo feeds back — more = longer tail.")
        .show(ui);
        knob("Mix", &mut v.delay_mix, level())
            .default(config::DEFAULT_DELAY_MIX)
            .hint("Dry/wet balance (0 = no delay heard).")
            .show(ui);
    });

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

    group(ui, "Master", |ui| {
        knob("Volume", &mut v.master, level())
            .default(config::DEFAULT_MASTER)
            .hint("Overall output level.")
            .show(ui);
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

/// The filter envelope's default shape (its reset target).
fn filter_env_defaults() -> AdsrParams {
    AdsrParams {
        attack: config::DEFAULT_FILTER_ENV_ATTACK_S,
        decay: config::DEFAULT_FILTER_ENV_DECAY_S,
        sustain: config::DEFAULT_FILTER_ENV_SUSTAIN,
        release: config::DEFAULT_FILTER_ENV_RELEASE_S,
    }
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
