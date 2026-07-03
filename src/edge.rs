//! Edge detection for GUI → audio control events.
//!
//! The GUI signals a one-shot action (note-on, record, play, delete) by bumping
//! a `u64` version counter in the shared params snapshot. The audio thread reads
//! the snapshot once per block and must act exactly once per bump, even though
//! it re-reads the same value on later blocks. [`Edge`] holds the last-seen
//! value and reports the change.

/// Tracks a GUI-bumped version counter and fires once per change.
#[derive(Clone, Copy, Debug, Default)]
pub struct Edge {
    last: u64,
}

impl Edge {
    /// Returns `true` exactly once each time `version` differs from the value
    /// seen on the previous call, and records the new value.
    pub fn fired(&mut self, version: u64) -> bool {
        let changed = version != self.last;
        self.last = version;
        changed
    }
}
