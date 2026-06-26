//! Pitch conversions shared across the DSP and input layers.

/// Converts a MIDI note number to frequency in Hz, with A4 (note 69) = 440 Hz.
pub fn midi_to_hz(note: u8) -> f32 {
    440.0 * 2.0f32.powf((note as f32 - 69.0) / 12.0)
}

/// Converts a detune amount in cents to a frequency multiplier
/// (1200 cents = one octave = ×2).
pub fn cents_to_ratio(cents: f32) -> f32 {
    if cents == 0.0 {
        1.0
    } else {
        2.0f32.powf(cents / 1200.0)
    }
}
