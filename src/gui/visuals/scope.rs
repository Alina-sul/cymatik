//! 2D visualization: oscilloscope (time domain) and spectrum (frequency
//! domain), drawn with the egui painter, with a toggle between them.

use crate::colormap::ColorMap;
use crate::colormap::oklab::Rgb;
use crate::dsp::config;
use crate::measure::linear_to_db;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

/// Converts a colormap [`Rgb`] to an egui color.
fn to_color32(c: Rgb) -> Color32 {
    let [r, g, b] = c.to_u8();
    Color32::from_rgb(r, g, b)
}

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

/// Draws the scope filling `height` pixels of the available width. The spectrum
/// is colored per-frequency by `colormap`; the waveform uses `accent`.
pub fn draw(
    ui: &mut egui::Ui,
    mode: ScopeMode,
    waveform: &[f32],
    spectrum: &[f32],
    sample_rate: f32,
    accent: Color32,
    colormap: &ColorMap,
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
        ScopeMode::Spectrum => draw_spectrum(&painter, rect, spectrum, sample_rate, colormap),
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

/// Draws the magnitude spectrum as colored bars: log-frequency x, dB height,
/// each bar colored by its frequency's pitch-class swatch (brightness = level).
fn draw_spectrum(
    painter: &egui::Painter,
    rect: Rect,
    spectrum: &[f32],
    sample_rate: f32,
    colormap: &ColorMap,
) {
    if spectrum.len() < 2 {
        return;
    }
    let bin_hz = sample_rate / config::FFT_SIZE as f32;
    let log_min = SPECTRUM_MIN_HZ.ln();
    let log_span = (SPECTRUM_MAX_HZ.ln() - log_min).max(f32::EPSILON);

    // Normalize a bin's dB magnitude to `[0, 1]` (floor → 0, 0 dB → 1).
    let level = |db: f32| ((db - config::DB_FLOOR) / -config::DB_FLOOR).clamp(0.0, 1.0);

    for (bin, &mag) in spectrum.iter().enumerate().skip(1) {
        let freq = bin as f32 * bin_hz;
        if !(SPECTRUM_MIN_HZ..=SPECTRUM_MAX_HZ).contains(&freq) {
            continue;
        }
        let t = level(linear_to_db(mag));
        let x = rect.left() + (freq.ln() - log_min) / log_span * rect.width();
        let top = rect.bottom() - t * rect.height();
        let color = to_color32(colormap.color_for_freq(freq, t));
        painter.vline(x, top..=rect.bottom(), Stroke::new(1.5, color));
    }
}
