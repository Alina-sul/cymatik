//! Measurement: turns a window of samples into a magnitude spectrum and a live
//! feature vector (frequency, RMS/peak dB, spectral centroid).
//!
//! The pure helpers (`rms`, `peak`, `linear_to_db`, `spectral_centroid`,
//! `dominant_frequency`) are unit-tested in isolation. [`Analyzer`] owns the
//! FFT plan + reusable buffers and ties them together. This runs on the GUI
//! thread (allocation is fine here), fed by the audio→GUI sample ring.

use crate::dsp::config;
use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;

/// The live feature vector extracted from one analysis window.
#[derive(Clone, Copy, Debug, Default)]
pub struct Features {
    /// Dominant frequency in Hz (0.0 when effectively silent).
    pub freq_hz: f32,
    /// RMS level in dBFS.
    pub rms_db: f32,
    /// Peak level in dBFS.
    pub peak_db: f32,
    /// Spectral centroid ("brightness") in Hz.
    pub centroid_hz: f32,
}

/// Converts a linear amplitude to dBFS, clamped at [`config::DB_FLOOR`].
pub fn linear_to_db(amplitude: f32) -> f32 {
    if amplitude <= 0.0 {
        return config::DB_FLOOR;
    }
    (20.0 * amplitude.log10()).max(config::DB_FLOOR)
}

/// Normalizes a dBFS level to `[0, 1]` ([`config::DB_FLOOR`] → 0, 0 dB → 1).
pub fn db_to_unit(db: f32) -> f32 {
    ((db - config::DB_FLOOR) / -config::DB_FLOOR).clamp(0.0, 1.0)
}

/// Root-mean-square of a sample window.
pub fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
    (sum_sq / samples.len() as f32).sqrt()
}

/// Peak absolute amplitude of a sample window.
pub fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |m, s| m.max(s.abs()))
}

/// Spectral centroid: the magnitude-weighted mean frequency, `bin_hz` being the
/// width of one spectrum bin. Returns 0.0 when the spectrum has no energy.
pub fn spectral_centroid(spectrum: &[f32], bin_hz: f32) -> f32 {
    let mut weighted = 0.0;
    let mut total = 0.0;
    for (bin, &mag) in spectrum.iter().enumerate() {
        weighted += bin as f32 * bin_hz * mag;
        total += mag;
    }
    if total > 0.0 { weighted / total } else { 0.0 }
}

/// Estimates the dominant frequency from a magnitude spectrum, using parabolic
/// interpolation around the peak bin for sub-bin accuracy. Bin 0 (DC) is
/// skipped. Returns 0.0 when the spectrum is empty or flat at zero.
pub fn dominant_frequency(spectrum: &[f32], bin_hz: f32) -> f32 {
    if spectrum.len() < 2 {
        return 0.0;
    }
    // Peak bin, excluding DC.
    let mut peak_bin = 1;
    let mut peak_mag = 0.0;
    for (bin, &mag) in spectrum.iter().enumerate().skip(1) {
        if mag > peak_mag {
            peak_mag = mag;
            peak_bin = bin;
        }
    }
    if peak_mag <= 0.0 {
        return 0.0;
    }

    // Parabolic interpolation using the two neighbours. Require `peak_bin >= 2`
    // so the left neighbour is never the DC bin (which can be large for a
    // windowed/offset signal and would bias low-note estimates).
    let delta = if peak_bin >= 2 && peak_bin + 1 < spectrum.len() {
        let a = spectrum[peak_bin - 1];
        let b = spectrum[peak_bin];
        let c = spectrum[peak_bin + 1];
        let denom = a - 2.0 * b + c;
        if denom != 0.0 {
            0.5 * (a - c) / denom
        } else {
            0.0
        }
    } else {
        0.0
    };

    (peak_bin as f32 + delta) * bin_hz
}

/// Owns the FFT plan and reusable buffers, producing a magnitude spectrum and
/// feature vector from successive sample windows.
pub struct Analyzer {
    fft: Arc<dyn Fft<f32>>,
    /// Hann window applied before the transform to reduce spectral leakage.
    window: Vec<f32>,
    /// Reused complex I/O buffer (length [`config::FFT_SIZE`]).
    buffer: Vec<Complex<f32>>,
    /// Reused FFT scratch space.
    scratch: Vec<Complex<f32>>,
    /// Magnitude spectrum, first half of the transform (length FFT_SIZE / 2).
    spectrum: Vec<f32>,
}

impl Default for Analyzer {
    fn default() -> Self {
        let n = config::FFT_SIZE;
        let fft = FftPlanner::new().plan_fft_forward(n);
        let scratch = vec![Complex::new(0.0, 0.0); fft.get_inplace_scratch_len()];
        Self {
            fft,
            window: hann_window(n),
            buffer: vec![Complex::new(0.0, 0.0); n],
            scratch,
            spectrum: vec![0.0; n / 2],
        }
    }
}

impl Analyzer {
    /// Analyzes the most recent [`config::FFT_SIZE`] samples of `samples`
    /// (zero-padded if shorter) at `sample_rate`, updating the internal spectrum
    /// and returning the feature vector.
    pub fn analyze(&mut self, samples: &[f32], sample_rate: f32) -> Features {
        let n = config::FFT_SIZE;
        let take = samples.len().min(n);
        let start = samples.len() - take;
        let time = &samples[start..];

        // Silence gate: below an inaudible level, skip the O(n log n) FFT and
        // freeze the frequency/centroid readouts (they would otherwise pick a
        // random spectral bin every frame on near-silent residue — a jittering
        // readout). Loudness is still reported truthfully. This also avoids
        // grinding the transform over silence while the GUI repaints.
        let rms_db = linear_to_db(rms(time));
        let peak_db = linear_to_db(peak(time));
        if rms_db <= config::ANALYSIS_SILENCE_DB {
            self.spectrum.iter_mut().for_each(|m| *m = 0.0);
            return Features {
                freq_hz: 0.0,
                rms_db,
                peak_db,
                centroid_hz: 0.0,
            };
        }

        // Window the newest `take` samples into the complex buffer; zero-pad the
        // front when fewer than `n` are available. During the brief startup
        // fill-up (`pad > 0`, first ~43 ms) the samples get the tail of the Hann
        // curve rather than a taper sized to `take`; this is a harmless one-time
        // transient that self-corrects once the buffer fills.
        let pad = n - take;
        for slot in self.buffer.iter_mut().take(pad) {
            *slot = Complex::new(0.0, 0.0);
        }
        for (i, &sample) in time.iter().enumerate() {
            let w = self.window[pad + i];
            self.buffer[pad + i] = Complex::new(sample * w, 0.0);
        }

        self.fft
            .process_with_scratch(&mut self.buffer, &mut self.scratch);

        // Magnitude of the first half, normalized by the window size.
        let norm = 1.0 / n as f32;
        for (bin, out) in self.spectrum.iter_mut().enumerate() {
            *out = self.buffer[bin].norm() * norm;
        }

        let bin_hz = sample_rate / n as f32;
        Features {
            freq_hz: dominant_frequency(&self.spectrum, bin_hz),
            rms_db,
            peak_db,
            centroid_hz: spectral_centroid(&self.spectrum, bin_hz),
        }
    }

    /// The most recently computed magnitude spectrum (first half of the FFT).
    pub fn spectrum(&self) -> &[f32] {
        &self.spectrum
    }
}

/// Builds a Hann window of length `n`.
fn hann_window(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| {
            let x = std::f32::consts::PI * i as f32 / (n - 1) as f32;
            x.sin().powi(2)
        })
        .collect()
}
