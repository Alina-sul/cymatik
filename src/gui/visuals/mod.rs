//! View modes and the visualization area (left column): the 2D scope/spectrum
//! and math panel (Phase 3), and the 3D stage viewport (Phase B).

pub mod colormap;
pub mod draw;
pub mod math_panel;
pub mod render3d;
pub mod scope;

use crate::colormap::ColorMap;
use crate::dsp::config;
use crate::dsp::osc::Waveform;
use crate::measure::Features;
use crate::params::StageControl;
use draw::DrawState;
use eframe::egui::{self, Color32, Vec2};
use math_panel::MathPanelState;
use scope::ScopeMode;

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
    pub colormap: &'a ColorMap,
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
///
/// `table` / `waveform` / `draw_state` back the editable draw canvas: in
/// `ScopeMode::Draw` the 2D area becomes a sketch pad whose curve is the
/// oscillator's wavetable.
#[allow(clippy::too_many_arguments)]
pub fn views_and_math(
    ui: &mut egui::Ui,
    view_mode: ViewMode,
    scope_mode: &mut ScopeMode,
    math: &mut MathPanelState,
    data: &ViewData,
    table: &mut [f32; config::WAVETABLE_LEN],
    waveform: &mut Waveform,
    draw_state: &mut DrawState,
    stage: &mut render3d::StageView,
    stage_ctl: &mut StageControl,
    accent: Color32,
) {
    // The 2D scope carries its own wave/spectrum/draw toggle.
    if matches!(view_mode, ViewMode::TwoD | ViewMode::Both) {
        scope::toggle(ui, scope_mode);
    }

    let total = ui.available_height();
    let views_h = ((total - 12.0) * 0.68).max(80.0);

    // Shared by the TwoD and Both arms so the scope call site stays single.
    // In draw mode the same slot hosts the editable canvas instead.
    let mode = *scope_mode;
    let draw_scope = |ui: &mut egui::Ui| match mode {
        ScopeMode::Draw => draw::canvas(ui, table, waveform, draw_state, accent),
        _ => scope::draw(
            ui,
            mode,
            data.waveform,
            data.spectrum,
            data.sample_rate,
            accent,
            data.colormap,
        ),
    };

    match view_mode {
        ViewMode::TwoD => sized(ui, views_h, draw_scope),
        ViewMode::ThreeD => sized(ui, views_h, |ui| {
            render3d::viewport(
                ui,
                stage,
                stage_ctl,
                data.colormap,
                accent,
                data.sample_rate,
            )
        }),
        ViewMode::Both => {
            ui.columns(2, |cols| {
                sized(&mut cols[0], views_h, draw_scope);
                sized(&mut cols[1], views_h, |ui| {
                    render3d::viewport(
                        ui,
                        stage,
                        stage_ctl,
                        data.colormap,
                        accent,
                        data.sample_rate,
                    )
                });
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

/// Plots `samples` (each in `[-1, 1]`) as a centered polyline across `rect`,
/// left → right. Shared by the oscilloscope (wave view) and the draw canvas.
pub(super) fn centered_polyline(
    painter: &egui::Painter,
    rect: egui::Rect,
    samples: &[f32],
    stroke: egui::Stroke,
) {
    if samples.len() < 2 {
        return;
    }
    let half = rect.height() * 0.5;
    let dx = rect.width() / (samples.len() - 1) as f32;
    let points: Vec<egui::Pos2> = samples
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            egui::Pos2::new(
                rect.left() + i as f32 * dx,
                rect.center().y - s.clamp(-1.0, 1.0) * half,
            )
        })
        .collect();
    painter.add(egui::Shape::line(points, stroke));
}

/// Runs `add` inside a fixed-height, full-width sub-UI.
fn sized(ui: &mut egui::Ui, height: f32, add: impl FnOnce(&mut egui::Ui)) {
    let size = Vec2::new(ui.available_width(), height);
    ui.allocate_ui(size, add);
}

/// A framed placeholder box with a vertically-centered title + subtitle.
/// Also the stage viewport's fallback when the wgpu renderer is unavailable.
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
