//! The looper / mixer panel: a Record button and one row per loop channel
//! (play/stop, mute, volume, delete).
//!
//! Reads the audio thread's [`LooperState`] for display and writes the
//! [`LooperControl`] the audio thread consumes. Edge actions (record, play,
//! delete) bump a version counter; continuous values (mute, volume) are set
//! directly.

use crate::looper::{LooperControl, LooperState};
use eframe::egui::{self, Color32, RichText};

/// Draws the looper panel. `control` is written into the params snapshot;
/// `state` is the latest display state from the audio thread; `sample_rate`
/// converts loop lengths to seconds.
pub(super) fn ui(
    ui: &mut egui::Ui,
    control: &mut LooperControl,
    state: &LooperState,
    sample_rate: f32,
) {
    let accent = ui.visuals().hyperlink_color;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Looper").strong().color(accent));

        // Record: red ● while any slot is recording.
        let recording = state.slots.iter().any(|s| s.recording);
        let (label, color) = if recording {
            ("● stop", Color32::from_rgb(0xE0, 0x50, 0x50))
        } else {
            ("● rec", ui.visuals().text_color())
        };
        if ui
            .button(RichText::new(label).color(color))
            .on_hover_text("Record the live output into the next free loop; click again to stop.")
            .clicked()
        {
            control.record_version += 1;
        }
    });

    for (i, slot) in state.slots.iter().enumerate() {
        ui.horizontal(|ui| {
            let sc = &mut control.slots[i];

            // Play / stop (only meaningful once the slot holds a loop).
            let play_label = if slot.playing { "⏸" } else { "▶" };
            if ui
                .add_enabled(slot.used && !slot.recording, egui::Button::new(play_label))
                .on_hover_text("Play / stop this loop")
                .clicked()
            {
                sc.play_version += 1;
            }

            // Status text.
            let status = if slot.recording {
                RichText::new("recording…").color(Color32::from_rgb(0xE0, 0x50, 0x50))
            } else if !slot.used {
                RichText::new("empty").weak()
            } else {
                RichText::new(format!("{:.1}s", slot.len_samples as f32 / sample_rate))
            };
            ui.label(status);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Delete.
                if ui
                    .add_enabled(slot.used, egui::Button::new("🗑"))
                    .on_hover_text("Delete this loop")
                    .clicked()
                {
                    sc.delete_version += 1;
                }
                // Mute.
                ui.add_enabled(slot.used, egui::Checkbox::new(&mut sc.mute, "M"))
                    .on_hover_text("Mute this loop");
                // Volume.
                ui.add_enabled(
                    slot.used,
                    egui::Slider::new(&mut sc.volume, 0.0..=1.0).show_value(false),
                )
                .on_hover_text("Loop volume");
            });
        });
    }
}
