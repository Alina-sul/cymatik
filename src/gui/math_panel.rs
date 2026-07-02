//! The math panel: shows the live feature vector and the active formulas with
//! their current values substituted in — the sound "as mathematics" this frame.

use crate::dsp::pitch::note_name;
use crate::measure::Features;
use eframe::egui::{self, RichText};

/// Draws the feature vector and active formulas for the given `features`.
pub fn ui(ui: &mut egui::Ui, features: &Features) {
    let accent = ui.visuals().hyperlink_color;

    ui.label(RichText::new("feature vector").strong().color(accent));
    let (note, octave) = note_name(features.freq_hz);
    row(
        ui,
        "freq",
        &format!("{:>8.1} Hz   {note}{octave}", features.freq_hz),
    );
    row(ui, "rms", &format!("{:>8.1} dB", features.rms_db));
    row(ui, "peak", &format!("{:>8.1} dB", features.peak_db));
    row(ui, "centroid", &format!("{:>8.1} Hz", features.centroid_hz));

    ui.add_space(8.0);
    ui.label(
        RichText::new("active formula — spectral centroid")
            .strong()
            .color(accent),
    );
    ui.monospace("C = Σ f·|X(f)| / Σ |X(f)|");
    ui.monospace(format!("  = {:.1} Hz", features.centroid_hz));
}

/// One aligned `label   value` row in monospace.
fn row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.monospace(format!("{label:<9}{value}"));
}
