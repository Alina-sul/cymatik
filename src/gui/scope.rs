//! 2D visualization: oscilloscope (time domain) and spectrum (frequency
//! domain), drawn with the egui painter, with a toggle between them.

use crate::dsp::config;
use crate::measure::linear_to_db;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

/// Which 2D view the scope panel shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ScopeMode {
    Wave,
    Spectrum,
}

/// Lowest / highest frequency shown on the (log-scaled) spectrum x-axis.
const SPECTRUM_MIN_HZ: f32 = 20.0;
const SPECTRUM_MAX_HZ: f32 = 20_000.0;

/// The Wave / Spectrum toggle row.
pub fn toggle(ui: &mut egui::Ui, mode: &mut ScopeMode) {
    ui.horizontal(|ui| {
        ui.selectable_value(mode, ScopeMode::Wave, "wave");
        ui.selectable_value(mode, ScopeMode::Spectrum, "spectrum");
    });
}

/// Draws the scope filling `height` pixels of the available width.
pub fn draw(
    ui: &mut egui::Ui,
    mode: ScopeMode,
    waveform: &[f32],
    spectrum: &[f32],
    sample_rate: f32,
    accent: Color32,
) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), ui.available_height()),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);

    // Backing panel + baseline.
    painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
    let grid = ui.visuals().weak_text_color().gamma_multiply(0.4);
    painter.hline(rect.x_range(), rect.center().y, Stroke::new(1.0, grid));

    match mode {
        ScopeMode::Wave => draw_wave(&painter, rect, waveform, accent),
        ScopeMode::Spectrum => draw_spectrum(&painter, rect, spectrum, sample_rate, accent),
    }
}

/// Draws the time-domain waveform as a centered polyline.
fn draw_wave(painter: &egui::Painter, rect: Rect, waveform: &[f32], accent: Color32) {
    if waveform.len() < 2 {
        return;
    }
    let half = rect.height() * 0.5;
    let dx = rect.width() / (waveform.len() - 1) as f32;
    let points: Vec<Pos2> = waveform
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let x = rect.left() + i as f32 * dx;
            let y = rect.center().y - s.clamp(-1.0, 1.0) * half;
            Pos2::new(x, y)
        })
        .collect();
    painter.add(egui::Shape::line(points, Stroke::new(1.5, accent)));
}

/// Draws the magnitude spectrum: log-frequency x, dB y.
fn draw_spectrum(
    painter: &egui::Painter,
    rect: Rect,
    spectrum: &[f32],
    sample_rate: f32,
    accent: Color32,
) {
    if spectrum.len() < 2 {
        return;
    }
    let bin_hz = sample_rate / config::FFT_SIZE as f32;
    let log_min = SPECTRUM_MIN_HZ.ln();
    let log_span = (SPECTRUM_MAX_HZ.ln() - log_min).max(f32::EPSILON);

    // Map a bin's dB magnitude to a y within the rect ([DB_FLOOR, 0] → bottom→top).
    let y_for_db = |db: f32| {
        let t = ((db - config::DB_FLOOR) / -config::DB_FLOOR).clamp(0.0, 1.0);
        rect.bottom() - t * rect.height()
    };

    let mut points = Vec::with_capacity(spectrum.len());
    for (bin, &mag) in spectrum.iter().enumerate().skip(1) {
        let freq = bin as f32 * bin_hz;
        if !(SPECTRUM_MIN_HZ..=SPECTRUM_MAX_HZ).contains(&freq) {
            continue;
        }
        let x = rect.left() + (freq.ln() - log_min) / log_span * rect.width();
        points.push(Pos2::new(x, y_for_db(linear_to_db(mag))));
    }
    if points.len() >= 2 {
        painter.add(egui::Shape::line(points, Stroke::new(1.5, accent)));
    }
}
