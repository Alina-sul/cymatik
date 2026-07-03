//! Color-map + OKLab integration tests.

use cymatik::colormap::oklab::{Rgb, blend, oklab_to_rgb, rgb_to_oklab};
use cymatik::colormap::{ColorMap, PITCH_CLASSES};
use cymatik::dsp::pitch::midi_to_hz;

#[test]
fn oklab_roundtrips() {
    for c in [
        Rgb::new(0.0, 0.0, 0.0),
        Rgb::new(1.0, 1.0, 1.0),
        Rgb::new(0.8, 0.2, 0.4),
        Rgb::new(0.1, 0.6, 0.9),
    ] {
        let back = oklab_to_rgb(rgb_to_oklab(c));
        assert!((back.r - c.r).abs() < 1e-3, "{c:?} -> {back:?}");
        assert!((back.g - c.g).abs() < 1e-3);
        assert!((back.b - c.b).abs() < 1e-3);
    }
}

#[test]
fn blend_of_equal_colors_is_that_color() {
    let c = Rgb::new(0.7, 0.3, 0.5);
    let out = blend(&[(c, 1.0), (c, 1.0)]);
    assert!((out.r - c.r).abs() < 1e-3 && (out.g - c.g).abs() < 1e-3);
}

#[test]
fn blend_of_zero_weight_is_black() {
    let out = blend(&[(Rgb::new(1.0, 1.0, 1.0), 0.0)]);
    assert_eq!(out, Rgb::new(0.0, 0.0, 0.0));
}

#[test]
fn default_swatches_are_distinct_and_valid() {
    let map = ColorMap::default();
    // All twelve differ from each other (a hue wheel).
    for i in 0..PITCH_CLASSES {
        for j in (i + 1)..PITCH_CLASSES {
            assert_ne!(map.swatches[i].to_u8(), map.swatches[j].to_u8());
        }
        // In range.
        let c = map.swatches[i];
        assert!((0.0..=1.0).contains(&c.r) && (0.0..=1.0).contains(&c.g));
    }
}

#[test]
fn pitch_class_maps_notes() {
    // A4 (MIDI 69) is pitch class 9; C4 (60) is 0; octaves share a class.
    assert_eq!(ColorMap::pitch_class(midi_to_hz(69)), 9);
    assert_eq!(ColorMap::pitch_class(midi_to_hz(60)), 0);
    assert_eq!(ColorMap::pitch_class(midi_to_hz(72)), 0); // C5, same as C4
}

#[test]
fn brightness_scales_toward_black() {
    let map = ColorMap::default();
    let hz = midi_to_hz(69);
    let dark = map.color_for_freq(hz, 0.0);
    let bright = map.color_for_freq(hz, 1.0);
    // Zero brightness is (near) black; full brightness is lighter.
    let lum = |c: Rgb| c.r + c.g + c.b;
    assert!(lum(dark) < lum(bright));
    assert!(lum(dark) < 0.1);
}

#[test]
fn silent_frequency_is_black() {
    let map = ColorMap::default();
    assert_eq!(map.color_for_freq(0.0, 1.0), Rgb::new(0.0, 0.0, 0.0));
}

#[test]
fn hex_save_load_roundtrips() {
    let map = ColorMap::default();
    let text = map.to_hex();
    let loaded = ColorMap::from_hex(&text).expect("parse");
    for i in 0..PITCH_CLASSES {
        assert_eq!(map.swatches[i].to_u8(), loaded.swatches[i].to_u8());
    }
}

#[test]
fn from_hex_rejects_bad_input() {
    assert!(ColorMap::from_hex("#FFFFFF").is_err()); // too few
    assert!(ColorMap::from_hex("not a color\n".repeat(12).as_str()).is_err());
    // A 6-byte line with a multi-byte char must error, not panic on a mid-char slice.
    assert!(ColorMap::from_hex("a£bcd\n".repeat(12).as_str()).is_err());
}
