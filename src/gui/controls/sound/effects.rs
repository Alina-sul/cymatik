//! Effects controls: drive and delay.

use super::super::knob::{group, knob};
use crate::dsp::config;
use crate::dsp::voice::VoiceParams;
use eframe::egui;

/// Draws the Drive and Delay groups.
pub(super) fn show(ui: &mut egui::Ui, v: &mut VoiceParams) {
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
        knob(
            "Mix",
            &mut v.delay_mix,
            config::LEVEL_MIN..=config::LEVEL_MAX,
        )
        .default(config::DEFAULT_DELAY_MIX)
        .hint("Dry/wet balance (0 = no delay heard).")
        .show(ui);
    });
}
