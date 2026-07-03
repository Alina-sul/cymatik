//! OKLab / OKLCh color conversions.
//!
//! OKLab is a perceptual color space: equal steps look equally different, and
//! blending/lightening in it avoids the muddy results of raw sRGB. We use it to
//! build the default hue wheel, to blend colors by weight, and to scale
//! brightness while keeping a color's hue. Formulas are Björn Ottosson's.

/// An sRGB color, gamma-encoded, each channel in `[0, 1]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Rgb {
    pub fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    /// Packs to 8-bit sRGB (as egui/color pickers use).
    pub fn to_u8(self) -> [u8; 3] {
        let q = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        [q(self.r), q(self.g), q(self.b)]
    }

    /// Builds from 8-bit sRGB.
    pub fn from_u8(rgb: [u8; 3]) -> Self {
        Self::new(
            rgb[0] as f32 / 255.0,
            rgb[1] as f32 / 255.0,
            rgb[2] as f32 / 255.0,
        )
    }
}

/// A color in OKLab (`l` = lightness, `a`/`b` = the opponent axes).
#[derive(Clone, Copy, Debug)]
pub struct Oklab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Converts an sRGB color to OKLab.
pub fn rgb_to_oklab(c: Rgb) -> Oklab {
    let r = srgb_to_linear(c.r);
    let g = srgb_to_linear(c.g);
    let b = srgb_to_linear(c.b);

    let l = 0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;

    let l_ = l.cbrt();
    let m_ = m.cbrt();
    let s_ = s.cbrt();

    Oklab {
        l: 0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_,
        a: 1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_,
        b: 0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_,
    }
}

/// Converts an OKLab color back to sRGB, clamped to `[0, 1]`.
pub fn oklab_to_rgb(c: Oklab) -> Rgb {
    let l_ = c.l + 0.396_337_78 * c.a + 0.215_803_76 * c.b;
    let m_ = c.l - 0.105_561_346 * c.a - 0.063_854_17 * c.b;
    let s_ = c.l - 0.089_484_18 * c.a - 1.291_485_5 * c.b;

    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;

    let r = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
    let g = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
    let b = -0.004_196_086 * l - 0.703_418_6 * m + 1.707_614_7 * s;

    Rgb::new(
        linear_to_srgb(r).clamp(0.0, 1.0),
        linear_to_srgb(g).clamp(0.0, 1.0),
        linear_to_srgb(b).clamp(0.0, 1.0),
    )
}

/// Builds an sRGB color from OKLCh: `lightness` and `chroma` with `hue` in turns
/// (`0..1` around the wheel).
pub fn oklch(lightness: f32, chroma: f32, hue_turns: f32) -> Rgb {
    let h = hue_turns * std::f32::consts::TAU;
    oklab_to_rgb(Oklab {
        l: lightness,
        a: chroma * h.cos(),
        b: chroma * h.sin(),
    })
}

/// Scales a color's OKLab lightness by `factor` (keeping its hue/chroma), for a
/// brightness-follows-loudness effect.
pub fn with_lightness_scale(c: Rgb, factor: f32) -> Rgb {
    let mut lab = rgb_to_oklab(c);
    lab.l *= factor.clamp(0.0, 1.0);
    oklab_to_rgb(lab)
}

/// Blends colors by weight in OKLab space (perceptual). Returns black if the
/// total weight is zero.
pub fn blend(colors: &[(Rgb, f32)]) -> Rgb {
    let total: f32 = colors.iter().map(|(_, w)| w).sum();
    if total <= 0.0 {
        return Rgb::new(0.0, 0.0, 0.0);
    }
    let (mut l, mut a, mut b) = (0.0, 0.0, 0.0);
    for &(c, w) in colors {
        let lab = rgb_to_oklab(c);
        l += lab.l * w;
        a += lab.a * w;
        b += lab.b * w;
    }
    oklab_to_rgb(Oklab {
        l: l / total,
        a: a / total,
        b: b / total,
    })
}
