//! Audio output: opens the default device via `cpal` and runs the synth voice.
//!
//! The audio thread reads the latest [`Params`] snapshot from a `triple_buffer`
//! (produced by the GUI) once per block, renders the monophonic voice per
//! sample, and writes the result to every channel. Per the real-time rule, the
//! callback never allocates, locks, or performs I/O.
//!
//! [`Params`]: crate::params::Params

mod stream;

use crate::dsp::stage::StageSnapshot;
use crate::looper::LooperState;
use crate::params::Params;
use crate::scope_buffer::SampleProducer;
use cpal::traits::{DeviceTrait, HostTrait};
use triple_buffer::{Input, Output};

/// Opens the default output device and starts the synth stream. Consumes the
/// receiving ends of the parameter and stage-snapshot `triple_buffer`s, the
/// producer end of the audio→GUI sample ring, and the producer ends of the
/// looper-state and stage-playhead buffers. Returns the running stream (keep
/// it alive; dropping it stops audio) and the device sample rate in Hz.
pub fn start(
    params_rx: Output<Params>,
    stage_snap_rx: Output<StageSnapshot>,
    scope_tx: SampleProducer,
    looper_state_tx: Input<LooperState>,
    stage_playhead_tx: Input<f32>,
) -> Result<(cpal::Stream, f32), Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("no default output device found")?;
    let config = device.default_output_config()?;

    println!("Output device: {device}");
    println!("Output config: {config:?}");

    // Dispatch on the device's native sample format.
    macro_rules! build {
        ($t:ty) => {
            stream::build::<$t>(
                &device,
                config.into(),
                params_rx,
                stage_snap_rx,
                scope_tx,
                looper_state_tx,
                stage_playhead_tx,
            )
        };
    }
    match config.sample_format() {
        cpal::SampleFormat::F32 => build!(f32),
        cpal::SampleFormat::I16 => build!(i16),
        cpal::SampleFormat::U16 => build!(u16),
        other => Err(format!("unsupported sample format: {other:?}").into()),
    }
}
