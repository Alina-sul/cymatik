//! Builds the cpal output stream and renders the voice in the audio callback.

use crate::dsp::voice::Voice;
use crate::edge::Edge;
use crate::looper::{Looper, LooperState};
use crate::params::Params;
use crate::scope_buffer::SampleProducer;
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use ringbuf::traits::Producer;
use triple_buffer::{Input, Output};

/// Builds the output stream for sample type `T` and starts playback. Returns the
/// running stream (which the caller must keep alive) and the device sample rate.
pub(super) fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut params_rx: Output<Params>,
    mut scope_tx: SampleProducer,
    mut looper_state_tx: Input<LooperState>,
) -> Result<(cpal::Stream, f32), Box<dyn std::error::Error>>
where
    T: SizedSample + FromSample<f32>,
{
    let sample_rate = config.sample_rate as f32;
    let channels = config.channels as usize;

    // cpal guarantees at least one channel, but the per-frame `chunks_mut`
    // below would panic on zero — fail loudly here rather than in the callback.
    if channels == 0 {
        return Err("audio device reported zero output channels".into());
    }

    let mut voice = Voice::new(sample_rate);
    let mut looper = Looper::new(sample_rate);
    // Audio-thread-local play state, edge-detected against the snapshot.
    let mut trigger_edge = Edge::default();
    let mut gate_open = false;

    let err_fn = |err| eprintln!("audio stream error: {err}");

    let stream = device.build_output_stream(
        config,
        move |output: &mut [T], _: &cpal::OutputCallbackInfo| {
            // Latest control snapshot from the GUI (wait-free).
            let params = *params_rx.read();
            voice.set_params(&params.voice);
            looper.apply_control(&params.looper);

            // A new note-on bumps the trigger: retrigger the envelope, but only
            // if the gate is actually open this snapshot. A key tapped and
            // released within one GUI frame bumps the trigger with the gate
            // already closed; retriggering then would attack and immediately
            // release in the same block (a blip). `fired` still consumes the
            // edge (it's the left operand), so that stale bump is swallowed.
            if trigger_edge.fired(params.trigger) && params.gate {
                voice.note_on();
                gate_open = true;
            }
            // Falling gate edge: release the note.
            if gate_open && !params.gate {
                voice.note_off();
                gate_open = false;
            }

            // Publish looper display state for the GUI (wait-free).
            looper_state_tx.write(looper.state());

            // Fast path: nothing can make sound — voice silent, delay dry, and
            // the looper idle. Feed silence to the scope so it flatlines.
            let voice_silent = !gate_open && !voice.is_active() && params.voice.delay_mix == 0.0;
            if voice_silent && !looper.is_active() {
                output.fill(T::from_sample(0.0f32));
                for _ in 0..output.len() / channels {
                    let _ = scope_tx.try_push(0.0);
                }
                return;
            }

            for frame in output.chunks_mut(channels) {
                // Mix the playing loops under the live voice (and record it).
                let mono = looper.process(voice.process());
                // Push the mono sample to the GUI scope (drop on overrun).
                let _ = scope_tx.try_push(mono);
                let value = T::from_sample(mono);
                for sample in frame.iter_mut() {
                    *sample = value;
                }
            }
        },
        err_fn,
        None,
    )?;

    stream.play()?;
    Ok((stream, sample_rate))
}
