//! View modes and the visualization area (left column).
//!
//! The 2D scope/spectrum (Phase 3), the 3D viewport (Phase 7), and the live math
//! panel (Phase 3) are not built yet. This lays out the `2D / 3D / Both` toggle
//! and framed placeholders so those phases drop straight into place.

use eframe::egui::{self, Vec2};

/// Which visualization fills the left column.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    TwoD,
    ThreeD,
    Both,
}

/// The `2D / 3D / Both` toggle row.
pub fn toggle(ui: &mut egui::Ui, mode: &mut ViewMode) {
    ui.horizontal(|ui| {
        ui.label("view");
        ui.selectable_value(mode, ViewMode::TwoD, "2D");
        ui.selectable_value(mode, ViewMode::ThreeD, "3D");
        ui.selectable_value(mode, ViewMode::Both, "both");
    });
}

/// Draws the visualization area for `mode`, then the math panel beneath it,
/// filling the available height.
pub fn views_and_math(ui: &mut egui::Ui, mode: ViewMode) {
    let total = ui.available_height();
    let views_h = ((total - 12.0) * 0.7).max(80.0);

    match mode {
        ViewMode::TwoD => placeholder(ui, views_h, "2D — oscilloscope / spectrum", "Phase 3"),
        ViewMode::ThreeD => placeholder(ui, views_h, "3D — generative view", "Phase 7"),
        ViewMode::Both => {
            ui.columns(2, |cols| {
                placeholder(&mut cols[0], views_h, "2D — scope / spectrum", "Phase 3");
                placeholder(&mut cols[1], views_h, "3D — generative", "Phase 7");
            });
        }
    }

    ui.add_space(8.0);
    let math_h = ui.available_height().max(60.0);
    placeholder(ui, math_h, "ƒ  feature vector & live formulas", "Phase 3");
}

/// A framed placeholder box with a vertically-centered title + subtitle.
fn placeholder(ui: &mut egui::Ui, height: f32, title: &str, subtitle: &str) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_size(Vec2::new(ui.available_width(), height));
        ui.vertical_centered(|ui| {
            ui.add_space(((height - 40.0) * 0.5).max(0.0));
            ui.strong(title);
            ui.weak(subtitle);
        });
    });
}
