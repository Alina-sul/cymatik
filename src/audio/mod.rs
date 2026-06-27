//! Audio output: opens the default device via `cpal` and runs the synth voice.
//!
//! The audio thread reads control parameters from [`SharedParams`] (lock-free
//! atomics) once per block, renders the monophonic voice per sample, and writes
//! the result to every channel. Per the real-time rule, the callback never
//! allocates, locks, or performs I/O.
//!
//! [`SharedParams`]: crate::params::SharedParams

mod stream;

use crate::params::SharedParams;
use cpal::traits::{DeviceTrait, HostTrait};
use std::sync::Arc;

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

    // Dispatch on the device's native sample format.
    match config.sample_format() {
        cpal::SampleFormat::F32 => stream::build::<f32>(&device, config.into(), shared),
        cpal::SampleFormat::I16 => stream::build::<i16>(&device, config.into(), shared),
        cpal::SampleFormat::U16 => stream::build::<u16>(&device, config.into(), shared),
        other => Err(format!("unsupported sample format: {other:?}").into()),
    }
}
