//! The looper: record the live output into loop channels, layer them, and mix
//! them under the live synth.
//!
//! [`Looper`] lives on the audio thread. The GUI drives it with a
//! [`LooperControl`] snapshot (carried in the params `triple_buffer`) using
//! version counters for edge events (record / play / delete), and reads back a
//! [`LooperState`] snapshot for display. Loop buffers are allocated once at
//! construction; nothing here allocates or locks in the per-sample path.

use crate::dsp::config;

/// Number of loop channels.
pub const SLOTS: usize = config::LOOPER_SLOTS;

/// Per-slot controls the GUI owns. `*_version` fields are bumped to signal an
/// edge event (the audio thread acts when the value changes).
#[derive(Clone, Copy, Debug)]
pub struct SlotControl {
    pub volume: f32,
    pub mute: bool,
    /// Bumped to toggle play/stop.
    pub play_version: u64,
    /// Bumped to clear the slot.
    pub delete_version: u64,
}

impl Default for SlotControl {
    fn default() -> Self {
        Self {
            volume: config::DEFAULT_LOOP_VOLUME,
            mute: false,
            play_version: 0,
            delete_version: 0,
        }
    }
}

/// The full looper control snapshot (GUI → audio).
#[derive(Clone, Copy, Debug)]
pub struct LooperControl {
    /// Bumped to toggle recording (start into the next free slot / stop).
    pub record_version: u64,
    pub slots: [SlotControl; SLOTS],
}

impl Default for LooperControl {
    fn default() -> Self {
        Self {
            record_version: 0,
            slots: [SlotControl::default(); SLOTS],
        }
    }
}

/// Per-slot display state (audio → GUI).
#[derive(Clone, Copy, Debug, Default)]
pub struct SlotState {
    /// True once the slot holds a recorded loop (or is recording).
    pub used: bool,
    pub recording: bool,
    pub playing: bool,
    pub len_samples: usize,
}

/// The full looper display snapshot (audio → GUI).
#[derive(Clone, Copy, Debug, Default)]
pub struct LooperState {
    pub slots: [SlotState; SLOTS],
}

/// One loop channel on the audio thread.
struct Slot {
    /// Pre-allocated buffer (max loop length); the first `len` samples are the
    /// recorded loop.
    buffer: Vec<f32>,
    len: usize,
    /// Playback read position.
    head: usize,
    playing: bool,
    mute: bool,
    volume: f32,
    last_play_version: u64,
    last_delete_version: u64,
}

impl Slot {
    fn new(max_len: usize) -> Self {
        Self {
            buffer: vec![0.0; max_len],
            len: 0,
            head: 0,
            playing: false,
            mute: false,
            volume: config::DEFAULT_LOOP_VOLUME,
            last_play_version: 0,
            last_delete_version: 0,
        }
    }

    fn clear(&mut self) {
        self.len = 0;
        self.head = 0;
        self.playing = false;
    }
}

/// The audio-thread looper: records the live signal, plays loops, and sums them.
pub struct Looper {
    slots: Vec<Slot>,
    max_len: usize,
    /// Which slot is currently recording, and its write position.
    recording: Option<usize>,
    rec_pos: usize,
    last_record_version: u64,
}

impl Looper {
    /// Creates a looper for the given sample rate (Hz). All loop buffers are
    /// allocated here.
    pub fn new(sample_rate: f32) -> Self {
        let max_len = (config::LOOP_MAX_SECONDS * sample_rate) as usize;
        Self {
            slots: (0..SLOTS).map(|_| Slot::new(max_len)).collect(),
            max_len,
            recording: None,
            rec_pos: 0,
            last_record_version: 0,
        }
    }

    /// Applies the latest control snapshot. Call once per audio block, before the
    /// per-sample `process` loop.
    pub fn apply_control(&mut self, control: &LooperControl) {
        if control.record_version != self.last_record_version {
            self.last_record_version = control.record_version;
            self.toggle_record();
        }

        for i in 0..self.slots.len() {
            let sc = control.slots[i];
            self.slots[i].mute = sc.mute;
            self.slots[i].volume = sc.volume;

            if sc.play_version != self.slots[i].last_play_version {
                self.slots[i].last_play_version = sc.play_version;
                if self.slots[i].len > 0 {
                    self.slots[i].playing = !self.slots[i].playing;
                    self.slots[i].head = 0;
                }
            }

            if sc.delete_version != self.slots[i].last_delete_version {
                self.slots[i].last_delete_version = sc.delete_version;
                if self.recording == Some(i) {
                    self.recording = None;
                }
                self.slots[i].clear();
            }
        }
    }

    /// Starts recording into the next free slot, or stops and finalizes the loop
    /// currently recording.
    fn toggle_record(&mut self) {
        if let Some(i) = self.recording.take() {
            self.finalize_recording(i);
        } else if let Some(i) = (0..self.slots.len()).find(|&i| self.slots[i].len == 0) {
            self.recording = Some(i);
            self.rec_pos = 0;
        }
    }

    /// Finalizes slot `i` after recording: sets its length and starts it playing.
    fn finalize_recording(&mut self, i: usize) {
        self.slots[i].len = self.rec_pos;
        self.slots[i].head = 0;
        self.slots[i].playing = self.rec_pos > 0;
        self.rec_pos = 0;
    }

    /// Processes one sample: records the live signal (if armed) and returns the
    /// live signal summed with every playing loop.
    pub fn process(&mut self, live: f32) -> f32 {
        // Record the live signal into the armed slot; auto-stop when full.
        if let Some(i) = self.recording {
            self.slots[i].buffer[self.rec_pos] = live;
            self.rec_pos += 1;
            if self.rec_pos >= self.max_len {
                self.recording = None;
                self.finalize_recording(i);
            }
        }

        // Sum all playing loops under the live signal.
        let mut out = live;
        for slot in &mut self.slots {
            if slot.playing && slot.len > 0 {
                if !slot.mute {
                    out += slot.buffer[slot.head] * slot.volume;
                }
                slot.head += 1;
                if slot.head >= slot.len {
                    slot.head = 0;
                }
            }
        }
        out
    }

    /// True while the looper is recording or any loop is playing — i.e. it can
    /// produce sound even when the live voice is silent.
    pub fn is_active(&self) -> bool {
        self.recording.is_some() || self.slots.iter().any(|s| s.playing && s.len > 0)
    }

    /// Builds the display snapshot for the GUI. Call once per audio block.
    pub fn state(&self) -> LooperState {
        let mut state = LooperState::default();
        for (i, slot) in self.slots.iter().enumerate() {
            state.slots[i] = SlotState {
                used: slot.len > 0 || self.recording == Some(i),
                recording: self.recording == Some(i),
                playing: slot.playing,
                len_samples: slot.len,
            };
        }
        state
    }
}
