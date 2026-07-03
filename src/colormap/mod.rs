//! Editable sound → color mapping.
//!
//! A [`ColorMap`] turns the live sound into color. It holds one editable color
//! per pitch class (C..B); the default is an OKLCh hue wheel (notes an octave
//! apart share a hue). Frequency chooses the swatch, loudness scales brightness,
//! and multiple tones blend perceptually in OKLab. Color perception is personal
//! (especially for synesthetes), so the mapping is fully editable and can be
//! saved to / loaded from a file.
//!
//! This is a GUI-side concern (it allocates for save/load); it lives at the crate
//! root, not in the real-time `dsp/`.

pub mod oklab;

use crate::dsp::config;
use crate::dsp::pitch::hz_to_midi;
use crate::measure::Features;
use oklab::{Rgb, oklch, with_lightness_scale};
use std::path::Path;

/// The twelve pitch classes (C, C#, … B).
pub const PITCH_CLASSES: usize = 12;

/// One editable color per pitch class, plus the routing that turns the feature
/// vector into a color.
#[derive(Clone, Debug)]
pub struct ColorMap {
    /// Color for each pitch class, indexed 0 = C … 11 = B.
    pub swatches: [Rgb; PITCH_CLASSES],
}

impl Default for ColorMap {
    fn default() -> Self {
        // OKLCh hue wheel: pitch class k → hue k/12, at a fixed lightness/chroma.
        let mut swatches = [Rgb::new(0.0, 0.0, 0.0); PITCH_CLASSES];
        for (k, swatch) in swatches.iter_mut().enumerate() {
            *swatch = oklch(
                config::COLORMAP_DEFAULT_LIGHTNESS,
                config::COLORMAP_DEFAULT_CHROMA,
                k as f32 / PITCH_CLASSES as f32,
            );
        }
        Self { swatches }
    }
}

impl ColorMap {
    /// The pitch class (0 = C) nearest to a frequency.
    pub fn pitch_class(hz: f32) -> usize {
        let midi = hz_to_midi(hz).round() as i32;
        midi.rem_euclid(PITCH_CLASSES as i32) as usize
    }

    /// Color for a single frequency, with `brightness` (0–1) scaling lightness.
    /// A non-positive frequency is black.
    pub fn color_for_freq(&self, hz: f32, brightness: f32) -> Rgb {
        if hz <= 0.0 {
            return Rgb::new(0.0, 0.0, 0.0);
        }
        with_lightness_scale(self.swatches[Self::pitch_class(hz)], brightness)
    }

    /// The dominant display color for a feature vector: the fundamental picks the
    /// swatch, the RMS level sets the brightness.
    pub fn color_for(&self, f: &Features) -> Rgb {
        self.color_for_freq(f.freq_hz, level_to_brightness(f.rms_db))
    }

    /// Serializes the swatches as twelve `#RRGGBB` lines.
    pub fn to_hex(&self) -> String {
        self.swatches
            .iter()
            .map(|c| {
                let [r, g, b] = c.to_u8();
                format!("#{r:02X}{g:02X}{b:02X}")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Parses twelve `#RRGGBB` lines back into a color map.
    pub fn from_hex(text: &str) -> Result<Self, String> {
        let colors: Vec<Rgb> = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(parse_hex)
            .collect::<Result<_, _>>()?;
        if colors.len() != PITCH_CLASSES {
            return Err(format!(
                "expected {PITCH_CLASSES} colors, got {}",
                colors.len()
            ));
        }
        let mut swatches = [Rgb::new(0.0, 0.0, 0.0); PITCH_CLASSES];
        swatches.copy_from_slice(&colors);
        Ok(Self { swatches })
    }

    /// Saves the mapping to `path`.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, self.to_hex())
    }

    /// Loads a mapping from `path`.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        Self::from_hex(&text)
    }
}

/// Maps a dBFS level to a brightness in `[0, 1]` (floor → 0, 0 dB → 1).
fn level_to_brightness(db: f32) -> f32 {
    ((db - config::DB_FLOOR) / -config::DB_FLOOR).clamp(0.0, 1.0)
}

/// Parses a `#RRGGBB` string into an [`Rgb`].
fn parse_hex(s: &str) -> Result<Rgb, String> {
    let hex = s.strip_prefix('#').unwrap_or(s);
    if hex.len() != 6 {
        return Err(format!("invalid color `{s}`"));
    }
    let byte = |i: usize| {
        u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| format!("invalid color `{s}`"))
    };
    Ok(Rgb::from_u8([byte(0)?, byte(2)?, byte(4)?]))
}
