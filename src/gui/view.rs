//! View modes and the visualization area (left column): the 2D scope/spectrum
//! and math panel (Phase 3), with the 3D viewport still a placeholder (Phase 7).

use super::math_panel::{self, MathPanelState};
use super::scope::{self, ScopeMode};
use crate::measure::Features;
use eframe::egui::{self, Color32, Vec2};

/// Which visualization fills the left column.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    TwoD,
    ThreeD,
    Both,
}

/// The data the visualization area reads each frame.
pub struct ViewData<'a> {
    pub waveform: &'a [f32],
    pub spectrum: &'a [f32],
    pub features: &'a Features,
    pub sample_rate: f32,
}

/// The `2D / 3D / Both` view-mode toggle row.
pub fn toggle(ui: &mut egui::Ui, mode: &mut ViewMode) {
    ui.horizontal(|ui| {
        ui.label("view");
        ui.selectable_value(mode, ViewMode::TwoD, "2D");
        ui.selectable_value(mode, ViewMode::ThreeD, "3D");
        ui.selectable_value(mode, ViewMode::Both, "both");
    });
}

/// Draws the visualization area for `view_mode`, then the math panel beneath it.
pub fn views_and_math(
    ui: &mut egui::Ui,
    view_mode: ViewMode,
    scope_mode: &mut ScopeMode,
    math: &mut MathPanelState,
    data: &ViewData,
    accent: Color32,
) {
    // The 2D scope carries its own wave/spectrum toggle.
    if matches!(view_mode, ViewMode::TwoD | ViewMode::Both) {
        scope::toggle(ui, scope_mode);
    }

    let total = ui.available_height();
    let views_h = ((total - 12.0) * 0.68).max(80.0);

    match view_mode {
        ViewMode::TwoD => {
            sized(ui, views_h, |ui| {
                scope::draw(
                    ui,
                    *scope_mode,
                    data.waveform,
                    data.spectrum,
                    data.sample_rate,
                    accent,
                )
            });
        }
        ViewMode::ThreeD => placeholder(ui, views_h, "3D — generative view", "Phase 7"),
        ViewMode::Both => {
            ui.columns(2, |cols| {
                sized(&mut cols[0], views_h, |ui| {
                    scope::draw(
                        ui,
                        *scope_mode,
                        data.waveform,
                        data.spectrum,
                        data.sample_rate,
                        accent,
                    )
                });
                placeholder(&mut cols[1], views_h, "3D — generative", "Phase 7");
            });
        }
    }

    ui.add_space(8.0);

    // The math panel fills the remaining height in its own bordered, scrollable
    // block — matching the other framed elements and never clipping its content.
    let math_h = ui.available_height().max(120.0);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(math_h - 12.0)
            .show(ui, |ui| {
                math_panel::ui(ui, math, data.features, data.sample_rate);
            });
    });
}

/// Runs `add` inside a fixed-height, full-width sub-UI.
fn sized(ui: &mut egui::Ui, height: f32, add: impl FnOnce(&mut egui::Ui)) {
    let size = Vec2::new(ui.available_width(), height);
    ui.allocate_ui(size, add);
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
