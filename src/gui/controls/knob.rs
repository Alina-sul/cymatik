//! Reusable slider building blocks for the control panel.
//!
//! [`knob`] is a builder: `knob(label, value, range)` then chain only the
//! options that differ from the defaults (2 decimals, no suffix, linear), and
//! finish with [`Knob::show`]. [`group`] draws a titled group box.

use eframe::egui::{self, RichText};
use std::ops::RangeInclusive;

/// A slider builder. Start with [`knob`], chain the non-default options, then
/// call [`Knob::show`].
pub(super) struct Knob<'a> {
    label: &'a str,
    value: &'a mut f32,
    range: RangeInclusive<f32>,
    default: f32,
    decimals: usize,
    suffix: &'a str,
    log: bool,
    hint: &'a str,
}

/// Starts a slider for `value` over `range`. Defaults: reset-to-range-start,
/// 2 decimals, no suffix, linear, no tooltip — override via the chain methods.
pub(super) fn knob<'a>(label: &'a str, value: &'a mut f32, range: RangeInclusive<f32>) -> Knob<'a> {
    let default = *range.start();
    Knob {
        label,
        value,
        range,
        default,
        decimals: 2,
        suffix: "",
        log: false,
        hint: "",
    }
}

impl<'a> Knob<'a> {
    /// Value restored on a double-click of the slider.
    pub(super) fn default(mut self, default: f32) -> Self {
        self.default = default;
        self
    }

    pub(super) fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    pub(super) fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }

    /// Log scale, for frequency-like ranges spanning many octaves.
    pub(super) fn log(mut self) -> Self {
        self.log = true;
        self
    }

    pub(super) fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }

    /// Draws the slider: accent-filled track, tooltip, double-click-to-reset.
    pub(super) fn show(self, ui: &mut egui::Ui) {
        let mut slider = egui::Slider::new(self.value, self.range)
            .text(self.label)
            .suffix(self.suffix)
            .max_decimals(self.decimals)
            .trailing_fill(true);
        if self.log {
            slider = slider.logarithmic(true);
        }
        if ui.add(slider).on_hover_text(self.hint).double_clicked() {
            *self.value = self.default;
        }
    }
}

/// A titled group box with an accent-colored header.
pub(super) fn group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(4.0);
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        let accent = ui.visuals().hyperlink_color;
        ui.label(RichText::new(title).strong().color(accent));
        ui.add_space(2.0);
        add(ui);
    });
}
