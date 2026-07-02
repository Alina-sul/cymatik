//! Audio→GUI sample transport for the oscilloscope and spectrum.
//!
//! The audio callback pushes each rendered mono sample into a lock-free SPSC
//! ring (the producer half); the GUI drains it each frame into a fixed rolling
//! window it can draw and analyze. Pushing is wait-free and allocation-free, so
//! it is safe from the real-time callback; on overrun the newest samples are
//! dropped (a stalled GUI simply misses a few frames of scope data).

use crate::dsp::config;
use ringbuf::traits::{Consumer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

/// Producer half held by the audio thread.
pub type SampleProducer = HeapProd<f32>;

/// Creates the sample ring, returning the producer (for the audio thread) and a
/// [`ScopeBuffer`] wrapping the consumer (for the GUI).
pub fn channel() -> (SampleProducer, ScopeBuffer) {
    let (prod, cons) = HeapRb::<f32>::new(config::SAMPLE_RING_CAPACITY).split();
    (prod, ScopeBuffer::new(cons))
}

/// The GUI-side rolling window of the most recent output samples.
pub struct ScopeBuffer {
    cons: HeapCons<f32>,
    /// Fixed-length ring of recent samples; `write` is the next slot to fill.
    samples: Vec<f32>,
    write: usize,
    filled: usize,
}

impl ScopeBuffer {
    fn new(cons: HeapCons<f32>) -> Self {
        // Hold enough history for a full FFT window (≥ the scope length).
        let capacity = config::FFT_SIZE.max(config::SCOPE_LEN);
        Self {
            cons,
            samples: vec![0.0; capacity],
            write: 0,
            filled: 0,
        }
    }

    /// Drains everything the audio thread has pushed into the rolling window.
    /// Call once per GUI frame before reading.
    pub fn pump(&mut self) {
        let cap = self.samples.len();
        while let Some(s) = self.cons.try_pop() {
            self.samples[self.write] = s;
            self.write = (self.write + 1) % cap;
            self.filled = (self.filled + 1).min(cap);
        }
    }

    /// Copies the most recent `count` samples (oldest → newest) into `out`,
    /// which is resized to `min(count, available)`.
    pub fn recent(&self, count: usize, out: &mut Vec<f32>) {
        let cap = self.samples.len();
        let n = count.min(self.filled);
        out.clear();
        // The newest sample is at `write - 1`; walk back `n`, then emit forward.
        let start = (self.write + cap - n) % cap;
        for i in 0..n {
            out.push(self.samples[(start + i) % cap]);
        }
    }
}
