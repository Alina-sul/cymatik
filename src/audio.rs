//! Audio output: opens the default device via `cpal` and runs the synth voice.
//!
//! The audio thread reads control parameters from [`SharedParams`] (lock-free
//! atomics) once per block, renders the monophonic [`Voice`] per sample, and
//! writes the result to every channel. Per the real-time rule, the callback
//! never allocates, locks, or performs I/O.

use crate::dsp::voice::Voice;
use crate::params::SharedParams;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use std::sync::Arc;

/// How long each key press sounds before the envelope is released. A fixed gate
/// lets the full ADSR shape play out per note while there is no real note-off
/// from the terminal (the GUI keyboard in Phase 2 replaces this with key
/// up/down).
const GATE_SECS: f32 = 0.7;

/// Opens the default output device and starts the synth stream. The returned
/// stream must be kept alive by the caller; dropping it stops audio.
pub fn start(shared: Arc<SharedParams>) -> Result<cpal::Stream, Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("no default output device found")?;
    let config = device.default_output_config()?;

    println!("Output device: {device}");
    println!("Output config: {config:?}");

    match config.sample_format() {
        cpal::SampleFormat::F32 => build_stream::<f32>(&device, config.into(), shared),
        cpal::SampleFormat::I16 => build_stream::<i16>(&device, config.into(), shared),
        cpal::SampleFormat::U16 => build_stream::<u16>(&device, config.into(), shared),
        other => Err(format!("unsupported sample format: {other:?}").into()),
    }
}

/// Builds the output stream for sample type `T` and starts playback.
fn build_stream<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    shared: Arc<SharedParams>,
) -> Result<cpal::Stream, Box<dyn std::error::Error>>
where
    T: SizedSample + FromSample<f32>,
{
    let sample_rate = config.sample_rate as f32;
    let channels = config.channels as usize;
    let gate_frames = (GATE_SECS * sample_rate) as u64;

    let mut voice = Voice::new(sample_rate);
    // Audio-thread-local note-gate state.
    let mut last_trigger: u64 = shared.trigger();
    let mut gate_remaining: u64 = 0;

    let err_fn = |err| eprintln!("audio stream error: {err}");

    let stream = device.build_output_stream(
        config,
        move |output: &mut [T], _: &cpal::OutputCallbackInfo| {
            // Refresh the control snapshot once per block.
            let params = shared.snapshot();
            voice.set_params(&params);

            // A new key press bumps the trigger: start the note and open the gate.
            let trigger = shared.trigger();
            if trigger != last_trigger {
                last_trigger = trigger;
                voice.note_on(shared.note_hz());
                gate_remaining = gate_frames;
            }

            // Fast path: when the gate is closed and the envelope has fully
            // decayed, the voice is silent — skip per-sample work.
            if gate_remaining == 0 && !voice.is_active() {
                let silence = T::from_sample(0.0f32);
                output.fill(silence);
                return;
            }

            for frame in output.chunks_mut(channels) {
                // Close the gate when it expires, releasing the envelope.
                if gate_remaining > 0 {
                    gate_remaining -= 1;
                    if gate_remaining == 0 {
                        voice.note_off();
                    }
                }

                let value = T::from_sample(voice.process());
                for sample in frame.iter_mut() {
                    *sample = value;
                }
            }
        },
        err_fn,
        None,
    )?;

    stream.play()?;
    Ok(stream)
}
