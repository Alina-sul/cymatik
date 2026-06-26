//! Audio output: opens the default device via `cpal` and runs the audio thread.
//!
//! Phase 0 plays a single test sine to validate the audio path. Later phases
//! replace the temporary tone generator with the hand-written DSP voice (see
//! `dsp/`), but the cpal setup and the allocation/lock-free callback contract
//! stay here.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use std::time::Duration;

/// Test-tone frequency in Hz (A4).
const FREQ_HZ: f32 = 440.0;
/// Output amplitude, kept well below clipping.
const AMPLITUDE: f32 = 0.2;
/// Linear fade applied at the start and end to avoid clicks (seconds).
const FADE_SECS: f32 = 0.01;

/// Opens the default output device and plays an A440 sine for `secs`, then
/// tears the stream down. Used to validate the audio path in Phase 0.
///
/// * `secs` — how long to play before returning.
/// * returns — `Ok(())` on clean playback, or the underlying device/stream error.
pub fn play_test_tone(secs: f32) -> Result<(), Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("no default output device found")?;
    let config = device.default_output_config()?;

    println!("Output device: {device}");
    println!("Output config: {config:?}");
    println!("Playing {FREQ_HZ} Hz for {secs} s...");

    match config.sample_format() {
        cpal::SampleFormat::F32 => run::<f32>(&device, config.into(), secs),
        cpal::SampleFormat::I16 => run::<i16>(&device, config.into(), secs),
        cpal::SampleFormat::U16 => run::<u16>(&device, config.into(), secs),
        other => Err(format!("unsupported sample format: {other:?}").into()),
    }
}

/// Builds the output stream for sample type `T`, plays the sine for `secs`,
/// then drops the stream.
///
/// * `device` — the output device to stream to.
/// * `config` — the chosen stream configuration (taken by value; cpal 0.18).
/// * `secs` — playback duration.
/// * returns — `Ok(())` once playback completes, or a stream-build error.
fn run<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    secs: f32,
) -> Result<(), Box<dyn std::error::Error>>
where
    T: SizedSample + FromSample<f32>,
{
    // cpal 0.18: `sample_rate` is a plain `u32` (no `.0` wrapper).
    let sample_rate = config.sample_rate as f32;
    let channels = config.channels as usize;

    // Total frames the tone will play, used to schedule the fade-out.
    let total_frames = (secs * sample_rate) as u64;
    let fade_frames = (FADE_SECS * sample_rate).max(1.0);

    // State owned by the audio callback — captured by value, never reallocated.
    let phase_inc = FREQ_HZ / sample_rate; // cycles per frame
    let mut phase: f32 = 0.0;
    let mut frame: u64 = 0;

    let err_fn = |err| eprintln!("audio stream error: {err}");

    let stream = device.build_output_stream(
        config,
        move |output: &mut [T], _: &cpal::OutputCallbackInfo| {
            for frame_slice in output.chunks_mut(channels) {
                // Sine via a normalized phase accumulator in [0, 1).
                let raw = (phase * std::f32::consts::TAU).sin();

                // Click-free linear fade in at the start, out at the end.
                let fade_in = (frame as f32 / fade_frames).min(1.0);
                let remaining = total_frames.saturating_sub(frame) as f32;
                let fade_out = (remaining / fade_frames).min(1.0);
                let gain = AMPLITUDE * fade_in * fade_out;

                let value = T::from_sample(raw * gain);
                for sample in frame_slice.iter_mut() {
                    *sample = value;
                }

                phase += phase_inc;
                if phase >= 1.0 {
                    phase -= 1.0;
                }
                frame += 1;
            }
        },
        err_fn,
        None,
    )?;

    stream.play()?;
    std::thread::sleep(Duration::from_secs_f32(secs + 0.1));
    Ok(())
}
