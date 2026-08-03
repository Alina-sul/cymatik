//! The control snapshot sent from the GUI to the audio thread.
//!
//! The GUI is the producer and the audio thread the consumer of a
//! `triple_buffer` carrying one [`Params`] value. The GUI publishes the whole
//! snapshot whenever it changes; the audio callback reads the latest one each
//! block — wait-free, no locks, no allocation (satisfying the real-time rule).

use crate::dsp::config;
use crate::dsp::voice::VoiceParams;
use crate::looper::LooperControl;

/// Controls for the stage voice (the 3D shapes → sound loop, Phase B).
#[derive(Clone, Copy, Debug)]
pub struct StageControl {
    /// Output level of the stage voice (0–1).
    pub level: f32,
    /// Seconds for one playhead sweep across the stage's X axis.
    pub loop_secs: f32,
}

impl Default for StageControl {
    fn default() -> Self {
        Self {
            level: config::DEFAULT_STAGE_LEVEL,
            loop_secs: config::DEFAULT_STAGE_LOOP_S,
        }
    }
}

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
    /// Stage-voice controls (level + loop length). The grid itself travels in
    /// its own `triple_buffer` — it's far bigger than the rest of the snapshot.
    pub stage: StageControl,
}
