//! Audio output: opens the default device via `cpal` and runs the synth voice.
//!
//! The audio thread reads the latest [`Params`] snapshot from a `triple_buffer`
//! (produced by the GUI) once per block, renders the monophonic voice per
//! sample, and writes the result to every channel. Per the real-time rule, the
//! callback never allocates, locks, or performs I/O.
//!
//! [`Params`]: crate::params::Params

mod stream;

use crate::params::Params;
use cpal::traits::{DeviceTrait, HostTrait};
use triple_buffer::Output;

/// Opens the default output device and starts the synth stream, consuming the
/// receiving end of the parameter `triple_buffer`. The returned stream must be
/// kept alive by the caller; dropping it stops audio.
pub fn start(params_rx: Output<Params>) -> Result<cpal::Stream, Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("no default output device found")?;
    let config = device.default_output_config()?;

    println!("Output device: {device}");
    println!("Output config: {config:?}");

    // Dispatch on the device's native sample format.
    match config.sample_format() {
        cpal::SampleFormat::F32 => stream::build::<f32>(&device, config.into(), params_rx),
        cpal::SampleFormat::I16 => stream::build::<i16>(&device, config.into(), params_rx),
        cpal::SampleFormat::U16 => stream::build::<u16>(&device, config.into(), params_rx),
        other => Err(format!("unsupported sample format: {other:?}").into()),
    }
}
