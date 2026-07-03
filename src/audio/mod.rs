//! Audio output: opens the default device via `cpal` and runs the synth voice.
//!
//! The audio thread reads the latest [`Params`] snapshot from a `triple_buffer`
//! (produced by the GUI) once per block, renders the monophonic voice per
//! sample, and writes the result to every channel. Per the real-time rule, the
//! callback never allocates, locks, or performs I/O.
//!
//! [`Params`]: crate::params::Params

mod stream;

use crate::looper::LooperState;
use crate::params::Params;
use crate::scope_buffer::SampleProducer;
use cpal::traits::{DeviceTrait, HostTrait};
use triple_buffer::{Input, Output};

/// Opens the default output device and starts the synth stream. Consumes the
/// receiving end of the parameter `triple_buffer`, the producer end of the
/// audio→GUI sample ring, and the producer end of the looper-state buffer.
/// Returns the running stream (keep it alive; dropping it stops audio) and the
/// device sample rate in Hz.
pub fn start(
    params_rx: Output<Params>,
    scope_tx: SampleProducer,
    looper_state_tx: Input<LooperState>,
) -> Result<(cpal::Stream, f32), Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("no default output device found")?;
    let config = device.default_output_config()?;

    println!("Output device: {device}");
    println!("Output config: {config:?}");

    // Dispatch on the device's native sample format.
    match config.sample_format() {
        cpal::SampleFormat::F32 => {
            stream::build::<f32>(&device, config.into(), params_rx, scope_tx, looper_state_tx)
        }
        cpal::SampleFormat::I16 => {
            stream::build::<i16>(&device, config.into(), params_rx, scope_tx, looper_state_tx)
        }
        cpal::SampleFormat::U16 => {
            stream::build::<u16>(&device, config.into(), params_rx, scope_tx, looper_state_tx)
        }
        other => Err(format!("unsupported sample format: {other:?}").into()),
    }
}
