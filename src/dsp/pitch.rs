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

/// Converts a detune amount in cents to a frequency multiplier
/// ([`config::CENTS_PER_OCTAVE`] cents = one octave = ×2).
pub fn cents_to_ratio(cents: f32) -> f32 {
    if cents == 0.0 {
        1.0
    } else {
        2.0f32.powf(cents / config::CENTS_PER_OCTAVE)
    }
}
