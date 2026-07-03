//! Appearance: dark / light theme tokens (here) and bundled fonts (`fonts`).

pub mod fonts;

use eframe::egui::{self, Color32, Visuals};

/// Recording indicator — theme-independent red (record button + status text).
pub const RECORD_RED: Color32 = Color32::from_rgb(0xE0, 0x50, 0x50);

/// The two design modes from the spec.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

impl Theme {
    /// Returns the other theme.
    pub fn toggled(self) -> Self {
        match self {
            Theme::Dark => Theme::Light,
            Theme::Light => Theme::Dark,
        }
    }

    /// Label for the toggle button (shows the mode it switches *to*).
    pub fn toggle_label(self) -> &'static str {
        match self {
            Theme::Dark => "☀ light",
            Theme::Light => "🌙 dark",
        }
    }

    /// The accent color — the one loud element; everything else stays quiet.
    fn accent(self) -> Color32 {
        match self {
            Theme::Dark => Color32::from_rgb(0xD9, 0x7B, 0xE8), // bright pink-purple
            Theme::Light => Color32::from_rgb(0x9B, 0x2F, 0xA8), // deep pink-purple
        }
    }

    fn background(self) -> Color32 {
        match self {
            Theme::Dark => Color32::from_rgb(0x0A, 0x0A, 0x0C), // near-black
            Theme::Light => Color32::from_rgb(0xFA, 0xFA, 0xF7), // paper
        }
    }

    fn text(self) -> Color32 {
        match self {
            Theme::Dark => Color32::from_rgb(0xE6, 0xE6, 0xE6),
            Theme::Light => Color32::from_rgb(0x1A, 0x1A, 0x1A), // dark ink
        }
    }
}

/// Applies the theme to the egui context for this frame.
pub fn apply(ctx: &egui::Context, theme: Theme) {
    let mut visuals = match theme {
        Theme::Dark => Visuals::dark(),
        Theme::Light => Visuals::light(),
    };

    let accent = theme.accent();
    visuals.panel_fill = theme.background();
    visuals.window_fill = theme.background();
    visuals.override_text_color = Some(theme.text());
    visuals.selection.bg_fill = accent;
    visuals.hyperlink_color = accent;
    // The accent shows on active/hovered widgets only — keep the rest calm.
    visuals.widgets.hovered.bg_stroke.color = accent;
    visuals.widgets.active.bg_stroke.color = accent;

    ctx.set_visuals(visuals);

    // A little more breathing room than the egui defaults.
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.slider_width = 150.0;
        style.spacing.button_padding = egui::vec2(8.0, 4.0);
    });
}
