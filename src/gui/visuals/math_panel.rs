//! The math panel: the sound as live numbers. A labelled feature vector (the
//! current measurements) and the formula behind a selected feature, shown with
//! its plain meaning, symbolic definition, the constants it uses (N, fs), and the
//! live value.
//!
//! This is a read-only window into the math the app computes. User-editable math
//! that *drives* output arrives later: the color mapping (Phase 6), a live meter
//! and an audio↔math feedback loop (see PLAN).

use crate::dsp::config;
use crate::dsp::pitch::note_name;
use crate::measure::Features;
use eframe::egui::{self, RichText};

/// A built-in feature the panel can explain.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    Centroid,
    Rms,
    Peak,
    Freq,
}

impl Builtin {
    const ALL: [Builtin; 4] = [
        Builtin::Centroid,
        Builtin::Rms,
        Builtin::Peak,
        Builtin::Freq,
    ];

    fn label(self) -> &'static str {
        match self {
            Builtin::Centroid => "centroid",
            Builtin::Rms => "RMS",
            Builtin::Peak => "peak",
            Builtin::Freq => "frequency",
        }
    }

    /// A plain-language description of what the feature measures.
    fn meaning(self) -> &'static str {
        match self {
            Builtin::Centroid => "brightness — the average frequency, weighted by loudness",
            Builtin::Rms => "loudness — the root-mean-square level of the samples",
            Builtin::Peak => "the loudest single sample in the window",
            Builtin::Freq => "pitch — the strongest frequency in the spectrum",
        }
    }

    /// The textbook (symbolic) definition.
    fn definition(self) -> &'static str {
        match self {
            Builtin::Centroid => "C = Σ f·|X(f)| / Σ |X(f)|",
            Builtin::Rms => "RMS = √( (1/N) · Σ x[n]² )",
            Builtin::Peak => "peak = max |x[n]|",
            Builtin::Freq => "f₀ = argmaxₖ |X(k)| · (fs / N)",
        }
    }

    /// The current value with its unit.
    fn value(self, f: &Features) -> String {
        match self {
            Builtin::Centroid => format!("{:.1} Hz", f.centroid_hz),
            Builtin::Rms => format!("{:.1} dB", f.rms_db),
            Builtin::Peak => format!("{:.1} dB", f.peak_db),
            Builtin::Freq => format!("{:.1} Hz", f.freq_hz),
        }
    }
}

/// Persistent state for the math panel: which feature's formula is shown.
pub struct MathPanelState {
    selected: Builtin,
}

impl Default for MathPanelState {
    fn default() -> Self {
        Self {
            selected: Builtin::Centroid,
        }
    }
}

/// Draws the feature vector and the selected feature's formula, against the
/// current `features` measured at `sample_rate`.
pub fn ui(ui: &mut egui::Ui, state: &mut MathPanelState, features: &Features, sample_rate: f32) {
    feature_vector(ui, features);
    ui.add_space(10.0);
    formula_section(ui, state, features, sample_rate);
}

/// The live measurements, each with its meaning.
fn feature_vector(ui: &mut egui::Ui, f: &Features) {
    heading(ui, "measurements (live)");
    let (note, octave) = note_name(f.freq_hz);
    measure_row(
        ui,
        "freq",
        &format!("{:.1} Hz  {note}{octave}", f.freq_hz),
        "dominant pitch",
    );
    measure_row(ui, "rms", &format!("{:.1} dB", f.rms_db), "loudness");
    measure_row(
        ui,
        "peak",
        &format!("{:.1} dB", f.peak_db),
        "loudest sample",
    );
    measure_row(
        ui,
        "centroid",
        &format!("{:.1} Hz", f.centroid_hz),
        "brightness",
    );
}

/// The selectable feature's formula: name, meaning, symbolic form, the constants
/// it uses, and the live value.
fn formula_section(ui: &mut egui::Ui, state: &mut MathPanelState, f: &Features, sample_rate: f32) {
    heading(ui, "formula");
    ui.horizontal_wrapped(|ui| {
        for b in Builtin::ALL {
            ui.selectable_value(&mut state.selected, b, b.label());
        }
    });

    let b = state.selected;
    ui.label(b.meaning());
    ui.label(RichText::new(b.definition()).monospace().weak());

    // Explain the constants that appear in the formulas.
    let n = config::FFT_SIZE;
    let bin = sample_rate / n as f32;
    ui.label(
        RichText::new(format!(
            "where  N = {n} samples (window),  fs = {sample_rate:.0} Hz,  bin = fs/N = {bin:.1} Hz"
        ))
        .monospace()
        .weak(),
    );

    ui.monospace(format!("= {}", b.value(f)));
}

/// An accent-colored section heading.
fn heading(ui: &mut egui::Ui, text: &str) {
    let accent = ui.visuals().hyperlink_color;
    ui.label(RichText::new(text).strong().color(accent));
}

/// One measurement row: `name  value  — meaning`.
fn measure_row(ui: &mut egui::Ui, name: &str, value: &str, meaning: &str) {
    ui.horizontal(|ui| {
        ui.monospace(format!("{name:<9}{value:<16}"));
        ui.weak(format!("— {meaning}"));
    });
}
