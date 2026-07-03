//! Custom fonts: Fira Code (proportional/labels) and Share Tech Mono
//! (monospace/readouts), bundled under `assets/fonts/` (both OFL-licensed).

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

const FIRA_CODE: &[u8] = include_bytes!("../../../assets/fonts/FiraCode-Regular.ttf");
const SHARE_TECH_MONO: &[u8] = include_bytes!("../../../assets/fonts/ShareTechMono-Regular.ttf");

/// Installs the bundled fonts as the primary proportional and monospace
/// families (keeping egui's defaults as fallbacks). Call once at startup.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "fira_code".to_owned(),
        Arc::new(FontData::from_static(FIRA_CODE)),
    );
    fonts.font_data.insert(
        "share_tech_mono".to_owned(),
        Arc::new(FontData::from_static(SHARE_TECH_MONO)),
    );

    // Primary = our font, then the egui defaults remain as fallbacks.
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "fira_code".to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "share_tech_mono".to_owned());

    ctx.set_fonts(fonts);
}
