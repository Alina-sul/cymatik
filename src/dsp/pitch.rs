//! Pitch conversions shared across the DSP and input layers.

use crate::dsp::config;

/// Converts a MIDI note number to frequency in Hz, tuned so that
/// [`config::A4_MIDI`] = [`config::A4_HZ`].
pub fn midi_to_hz(note: u8) -> f32 {
    config::A4_HZ
        * 2.0f32.powf((note as f32 - config::A4_MIDI as f32) / config::SEMITONES_PER_OCTAVE)
}

/// Converts a frequency in Hz to a (fractional) MIDI note number — the inverse
/// of [`midi_to_hz`].
pub fn hz_to_midi(hz: f32) -> f32 {
    config::A4_MIDI as f32 + config::SEMITONES_PER_OCTAVE * (hz / config::A4_HZ).log2()
}

/// Note names for one octave, indexed by pitch class (0 = C).
pub const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Formats a frequency as the nearest note name and octave (e.g. `("A", 4)`).
/// A non-positive frequency returns `("—", 0)`.
pub fn note_name(hz: f32) -> (&'static str, i32) {
    if hz <= 0.0 {
        return ("—", 0);
    }
    let midi = hz_to_midi(hz).round() as i32;
    (
        NOTE_NAMES[midi.rem_euclid(12) as usize],
        midi.div_euclid(12) - 1,
    )
}

/// Converts a detune amount in cents to a frequency multiplier
/// ([`config::CENTS_PER_OCTAVE`] cents = one octave = ×2).
pub fn cents_to_ratio(cents: f32) -> f32 {
    if cents == 0.0 {
        1.0
    } else {
        2.0f32.powf(cents / config::CENTS_PER_OCTAVE)
    }
}
