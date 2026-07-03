//! The control snapshot sent from the GUI to the audio thread.
//!
//! The GUI is the producer and the audio thread the consumer of a
//! `triple_buffer` carrying one [`Params`] value. The GUI publishes the whole
//! snapshot whenever it changes; the audio callback reads the latest one each
//! block — wait-free, no locks, no allocation (satisfying the real-time rule).

use crate::dsp::voice::VoiceParams;
use crate::looper::LooperControl;

/// A full control snapshot: the voice parameters plus the play and looper state.
#[derive(Clone, Copy, Debug, Default)]
pub struct Params {
    /// Sound parameters (waveform, frequency, filter, envelope, …).
    pub voice: VoiceParams,
    /// True while a note is held (keyboard) or the drone "hold" is on.
    pub gate: bool,
    /// Incremented by the GUI on every note-on so the audio thread can retrigger
    /// the envelope even when the gate was already open (legato vs. retrigger).
    pub trigger: u64,
    /// Looper controls (record / per-slot play / mute / volume / delete).
    pub looper: LooperControl,
}
