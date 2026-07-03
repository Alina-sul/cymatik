//! Filter and filter-envelope controls.

use super::super::knob::{group, knob};
use super::adsr_knobs;
use crate::dsp::config;
use crate::dsp::env::AdsrParams;
use crate::dsp::filter::FilterType;
use crate::dsp::voice::VoiceParams;
use eframe::egui;

/// Draws the Filter and Filter Env groups.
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
