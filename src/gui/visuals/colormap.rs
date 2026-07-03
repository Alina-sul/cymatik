//! The color-map editor: twelve editable pitch-class swatches, plus save / load
//! / reset. Editing a swatch instantly recolors the spectrum.

use crate::colormap::oklab::Rgb;
use crate::colormap::{ColorMap, PITCH_CLASSES};
use eframe::egui::{self, RichText};
use std::path::PathBuf;

/// Note name per pitch class (0 = C).
const NOTE_NAMES: [&str; PITCH_CLASSES] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// The file a personal mapping is saved to / loaded from.
fn colormap_path() -> PathBuf {
    PathBuf::from("cymatik-colors.txt")
}

/// Persistent editor state: a one-line status after a save/load.
#[derive(Default)]
pub struct ColorMapEditor {
    status: String,
}

impl ColorMapEditor {
    /// Draws the editor (a collapsible section), editing `map` in place.
    pub fn ui(&mut self, ui: &mut egui::Ui, map: &mut ColorMap) {
        let accent = ui.visuals().hyperlink_color;
        egui::CollapsingHeader::new(RichText::new("🎨 colors").color(accent))
            .default_open(false)
            .show(ui, |ui| {
                self.swatches(ui, map);
                ui.add_space(4.0);
                self.actions(ui, map);
            });
    }

    /// The twelve pitch-class color pickers.
    fn swatches(&self, ui: &mut egui::Ui, map: &mut ColorMap) {
        ui.horizontal_wrapped(|ui| {
            for (i, name) in NOTE_NAMES.iter().enumerate() {
                ui.vertical(|ui| {
                    ui.small(*name);
                    let mut rgb = map.swatches[i].to_u8();
                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        map.swatches[i] = Rgb::from_u8(rgb);
                    }
                });
            }
        });
    }

    /// Save / load / reset buttons and the status line.
    fn actions(&mut self, ui: &mut egui::Ui, map: &mut ColorMap) {
        ui.horizontal(|ui| {
            let path = colormap_path();
            if ui.button("Save").clicked() {
                self.status = match map.save(&path) {
                    Ok(()) => format!("saved → {}", path.display()),
                    Err(e) => format!("save failed: {e}"),
                };
            }
            if ui.button("Load").clicked() {
                match ColorMap::load(&path) {
                    Ok(loaded) => {
                        *map = loaded;
                        self.status = format!("loaded ← {}", path.display());
                    }
                    Err(e) => self.status = format!("load failed: {e}"),
                }
            }
            if ui.button("Reset").clicked() {
                *map = ColorMap::default();
                self.status = "reset to default hue wheel".to_owned();
            }
        });
        if !self.status.is_empty() {
            ui.small(RichText::new(&self.status).weak());
        }
    }
}
