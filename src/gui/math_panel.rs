//! The math panel: the sound as live numbers. A labelled feature vector (the
//! current measurements), a selectable built-in formula shown with its meaning +
//! live value, and a user-editable expression that combines the variables into a
//! derived value evaluated every frame.

use crate::dsp::pitch::note_name;
use crate::formula::{self, Expr};
use crate::measure::Features;
use eframe::egui::{self, RichText};

/// A built-in formula the panel can highlight.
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

    /// A plain-language description of what the formula measures.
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
            Builtin::Rms => "RMS = √( (1/N) Σ x[n]² )",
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

/// Example custom expressions offered as one-click buttons: `(expr, what it is)`.
const EXAMPLES: [(&str, &str); 3] = [
    (
        "centroid / freq",
        "brightness relative to pitch (≈1 = pure tone)",
    ),
    (
        "peak - rms",
        "crest factor: how peaky vs. steady the sound is (dB)",
    ),
    (
        "log2(centroid / freq)",
        "brightness in octaves above the fundamental",
    ),
];

/// Persistent state for the math panel: which built-in is featured, and the
/// user's custom expression with its cached parse result.
pub struct MathPanelState {
    selected: Builtin,
    custom: String,
    /// Cached parse of `custom`; `None` when the field is empty.
    parsed: Option<Result<Expr, String>>,
}

impl Default for MathPanelState {
    fn default() -> Self {
        Self {
            selected: Builtin::Centroid,
            custom: String::new(),
            parsed: None,
        }
    }
}

impl MathPanelState {
    /// Sets the custom expression and reparses it.
    fn set_custom(&mut self, expr: &str) {
        self.custom = expr.to_owned();
        self.reparse();
    }

    /// Reparses the custom expression after the text changes.
    fn reparse(&mut self) {
        let trimmed = self.custom.trim();
        self.parsed = if trimmed.is_empty() {
            None
        } else {
            Some(formula::parse(trimmed))
        };
    }
}

/// Draws the whole math panel against the current `features`.
pub fn ui(ui: &mut egui::Ui, state: &mut MathPanelState, features: &Features) {
    feature_vector(ui, features);
    ui.add_space(10.0);
    formula_section(ui, state, features);
    ui.add_space(10.0);
    custom_section(ui, state, features);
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

/// The selectable built-in formula: name, meaning, symbolic form, and value.
fn formula_section(ui: &mut egui::Ui, state: &mut MathPanelState, f: &Features) {
    heading(ui, "formula");
    ui.horizontal_wrapped(|ui| {
        for b in Builtin::ALL {
            ui.selectable_value(&mut state.selected, b, b.label());
        }
    });
    let b = state.selected;
    ui.label(b.meaning());
    ui.label(RichText::new(b.definition()).monospace().weak());
    ui.monospace(format!("= {}", b.value(f)));
}

/// The user-editable expression, with a variable legend and example buttons.
fn custom_section(ui: &mut egui::Ui, state: &mut MathPanelState, f: &Features) {
    heading(ui, "custom value");
    ui.label("Combine the measurements into your own live number:");

    // Legend: the variables and their current values.
    ui.label(
        RichText::new(format!(
            "freq={:.0}  rms={:.1}  peak={:.1}  centroid={:.0}",
            f.freq_hz, f.rms_db, f.peak_db, f.centroid_hz
        ))
        .monospace()
        .weak(),
    );

    // One-click examples.
    ui.horizontal_wrapped(|ui| {
        ui.label("try:");
        for (expr, what) in EXAMPLES {
            if ui.button(expr).on_hover_text(what).clicked() {
                state.set_custom(expr);
            }
        }
    });

    // The editable field.
    let edit = egui::TextEdit::singleline(&mut state.custom)
        .hint_text("e.g. centroid / freq")
        .desired_width(f32::INFINITY);
    if ui.add(edit).changed() {
        state.reparse();
    }

    show_custom_result(ui, state, f);
}

/// Evaluates and shows the custom expression's result, or a parse/eval error.
fn show_custom_result(ui: &mut egui::Ui, state: &MathPanelState, features: &Features) {
    let resolve = |name: &str| match name {
        "freq" => Some(features.freq_hz),
        "rms" => Some(features.rms_db),
        "peak" => Some(features.peak_db),
        "centroid" => Some(features.centroid_hz),
        _ => None,
    };
    match &state.parsed {
        None => {}
        Some(Ok(expr)) => match formula::eval(expr, &resolve) {
            Ok(value) => {
                ui.monospace(format!("= {value:.3}"));
            }
            Err(err) => error_line(ui, &err),
        },
        Some(Err(err)) => error_line(ui, err),
    }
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

/// Shows an error line in the warning color.
fn error_line(ui: &mut egui::Ui, err: &str) {
    ui.monospace(RichText::new(format!("⚠ {err}")).color(ui.visuals().warn_fg_color));
}
