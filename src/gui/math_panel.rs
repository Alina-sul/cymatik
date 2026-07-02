//! The math panel: the live feature vector, a selectable built-in formula shown
//! with its current value substituted, and a user-editable custom expression
//! evaluated live over the feature variables.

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

    /// The formula's definition (LHS = RHS form).
    fn definition(self) -> &'static str {
        match self {
            Builtin::Centroid => "C = Σ f·|X(f)| / Σ |X(f)|",
            Builtin::Rms => "RMS = √( (1/N) Σ x[n]² )",
            Builtin::Peak => "peak = max |x[n]|",
            Builtin::Freq => "f₀ = argmaxₖ |X(k)| · (fs / N)",
        }
    }

    /// The current value line for this formula.
    fn value_line(self, f: &Features) -> String {
        match self {
            Builtin::Centroid => format!("  = {:.1} Hz", f.centroid_hz),
            Builtin::Rms => format!("  = {:.1} dB", f.rms_db),
            Builtin::Peak => format!("  = {:.1} dB", f.peak_db),
            Builtin::Freq => format!("  = {:.1} Hz", f.freq_hz),
        }
    }
}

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

/// Draws the feature vector, the selected built-in formula, and the custom
/// expression evaluated against `features`.
pub fn ui(ui: &mut egui::Ui, state: &mut MathPanelState, features: &Features) {
    let accent = ui.visuals().hyperlink_color;

    // Live feature vector.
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

    // Selectable built-in formula.
    ui.add_space(8.0);
    ui.label(RichText::new("formula").strong().color(accent));
    ui.horizontal_wrapped(|ui| {
        for b in Builtin::ALL {
            ui.selectable_value(&mut state.selected, b, b.label());
        }
    });
    ui.monospace(state.selected.definition());
    ui.monospace(state.selected.value_line(features));

    // User-editable custom expression.
    ui.add_space(8.0);
    ui.label(RichText::new("custom").strong().color(accent));
    ui.monospace("vars: freq rms peak centroid   fns: abs sqrt ln log log2");
    if ui.text_edit_singleline(&mut state.custom).changed() {
        state.reparse();
    }
    show_custom_result(ui, state, features);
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
                ui.monospace(format!("  = {value:.3}"));
            }
            Err(err) => error_line(ui, &err),
        },
        Some(Err(err)) => error_line(ui, err),
    }
}

/// Shows an error line in the warning color.
fn error_line(ui: &mut egui::Ui, err: &str) {
    ui.monospace(RichText::new(format!("  ⚠ {err}")).color(ui.visuals().warn_fg_color));
}

/// One aligned `label   value` row in monospace.
fn row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.monospace(format!("{label:<9}{value}"));
}
