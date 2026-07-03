//! View modes and the visualization area (left column): the 2D scope/spectrum,
//! the wgpu 3D cymatics viewport (`render3d`), and the math panel — with a
//! `2D / 3D / both` toggle.

pub mod colormap;
pub mod math_panel;
pub mod render3d;
pub mod scope;

use crate::colormap::ColorMap;
use crate::colormap::oklab::Rgb;
use crate::dsp::config;
use crate::measure::{Features, linear_to_db};
use eframe::egui::{self, Color32, Vec2};
use math_panel::MathPanelState;
use render3d::{Mode3d, SHAPE_BINS};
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
    /// Animation clock (seconds) for the 3D view.
    pub time: f32,
    /// Whether the wgpu 3D viewport is available (else a placeholder is shown).
    pub has_3d: bool,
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
    mode3d: &mut Mode3d,
    math: &mut MathPanelState,
    data: &ViewData,
    accent: Color32,
) {
    // Each view carries its own sub-toggle.
    if matches!(view_mode, ViewMode::TwoD | ViewMode::Both) {
        scope::toggle(ui, scope_mode);
    }
    if matches!(view_mode, ViewMode::ThreeD | ViewMode::Both) {
        mode3d_toggle(ui, mode3d);
    }

    let total = ui.available_height();
    let views_h = ((total - 12.0) * 0.68).max(80.0);

    // What drives the 3D view this frame.
    let color = view_color(data);
    let rms01 = ((data.features.rms_db - config::DB_FLOOR) / -config::DB_FLOOR).clamp(0.0, 1.0);
    let shape_spec = shape_spectrum(data.spectrum, data.sample_rate);
    let mode = *mode3d;

    // Shared closures so each call site stays single across the match arms.
    let draw_scope = |ui: &mut egui::Ui| {
        scope::draw(
            ui,
            *scope_mode,
            data.waveform,
            data.spectrum,
            data.sample_rate,
            accent,
            data.colormap,
        );
    };
    let draw_3d = |ui: &mut egui::Ui| {
        if data.has_3d {
            render3d::paint(
                ui,
                mode,
                data.time,
                color,
                data.features.freq_hz,
                rms01,
                data.features.centroid_hz,
                &shape_spec,
            );
        } else {
            placeholder(ui, views_h, "3D — needs the wgpu backend", "unavailable");
        }
    };

    match view_mode {
        ViewMode::TwoD => sized(ui, views_h, draw_scope),
        ViewMode::ThreeD => sized(ui, views_h, draw_3d),
        ViewMode::Both => {
            ui.columns(2, |cols| {
                sized(&mut cols[0], views_h, draw_scope);
                sized(&mut cols[1], views_h, draw_3d);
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

/// The `shape / cymatics` toggle for the 3D view.
fn mode3d_toggle(ui: &mut egui::Ui, mode: &mut Mode3d) {
    ui.horizontal(|ui| {
        ui.selectable_value(mode, Mode3d::Shape, "shape");
        ui.selectable_value(mode, Mode3d::Cymatics, "cymatics");
    });
}

/// Samples the magnitude spectrum at [`SHAPE_BINS`] log-spaced frequencies
/// (20 Hz–8 kHz), each normalized to `[0, 1]` — the displacement the sound shape
/// applies around the sphere.
fn shape_spectrum(spectrum: &[f32], sample_rate: f32) -> [f32; SHAPE_BINS] {
    let mut out = [0.0; SHAPE_BINS];
    if spectrum.len() < 2 {
        return out;
    }
    let bin_hz = sample_rate / config::FFT_SIZE as f32;
    let log_min = 20.0_f32.ln();
    let log_max = 8_000.0_f32.ln();
    for (k, slot) in out.iter_mut().enumerate() {
        let t = k as f32 / (SHAPE_BINS - 1) as f32;
        let freq = (log_min + t * (log_max - log_min)).exp();
        let bin = (freq / bin_hz) as usize;
        if bin < spectrum.len() {
            let db = linear_to_db(spectrum[bin]);
            *slot = ((db - config::DB_FLOOR) / -config::DB_FLOOR).clamp(0.0, 1.0);
        }
    }
    out
}

/// The dominant color for the 3D view: the fundamental's swatch at full
/// brightness, or a neutral tint when there's no pitch (silence).
fn view_color(data: &ViewData) -> [f32; 3] {
    let rgb = if data.features.freq_hz > 0.0 {
        data.colormap.color_for_freq(data.features.freq_hz, 1.0)
    } else {
        Rgb::new(0.55, 0.55, 0.70)
    };
    [rgb.r, rgb.g, rgb.b]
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
