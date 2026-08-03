//! Builds the cpal output stream and renders the voice in the audio callback.

use crate::dsp::stage::{StageBank, StageChain, StageGrid};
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
    mut stage_grid_rx: Output<StageGrid>,
    mut scope_tx: SampleProducer,
    mut looper_state_tx: Input<LooperState>,
    mut stage_playhead_tx: Input<f32>,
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
    let mut stage = StageBank::new(sample_rate);
    let mut stage_chain = StageChain::new(sample_rate);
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
            stage_chain.set_params(&params.voice);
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

            // Latest stage grid from the GUI (wait-free); the playhead sweeps
            // it whether or not it currently sounds.
            let grid = stage_grid_rx.read();
            let stage_live = params.stage.level > 0.0 && (grid.has_content() || !stage.is_quiet());

            // Fast path: nothing can make sound — voice silent, delay dry,
            // looper idle, stage empty or muted. Feed silence to the scope so
            // it flatlines; the stage playhead still keeps visual time.
            let voice_silent = !gate_open && !voice.is_active() && params.voice.delay_mix == 0.0;
            if voice_silent && !looper.is_active() && !stage_live {
                let frames = output.len() / channels;
                stage.advance_silent(frames, params.stage.loop_secs);
                stage_playhead_tx.write(stage.playhead());
                output.fill(T::from_sample(0.0f32));
                for _ in 0..frames {
                    let _ = scope_tx.try_push(0.0);
                }
                return;
            }

            for frame in output.chunks_mut(channels) {
                // The stage voice runs through its modifier chain (the synth's
                // filter → drive → delay, same knobs) and sums beside the live
                // voice; the looper mixes its playing loops under (and
                // records) the live voice only. With the stage itself quiet
                // the chain still processes silence so a delay tail rings out
                // (the fast path above already requires a dry delay).
                // Gain staging mirrors the voice: source → filter → drive →
                // delay, with the stage level as the post-fader — so drive
                // sees the signal hot enough to actually saturate, and muting
                // the level also mutes the tail.
                let stage_out = if stage_live {
                    let raw = stage.tick(grid, params.stage.loop_secs, &params.voice.wavetable);
                    stage_chain.process(raw, &params.voice) * params.stage.level
                } else if params.voice.delay_mix > 0.0 {
                    stage_chain.process(0.0, &params.voice) * params.stage.level
                } else {
                    0.0
                };
                let mono = looper.process(voice.process()) + stage_out;
                // Push the mono sample to the GUI scope (drop on overrun).
                let _ = scope_tx.try_push(mono);
                let value = T::from_sample(mono);
                for sample in frame.iter_mut() {
                    *sample = value;
                }
            }
            if !stage_live {
                stage.advance_silent(output.len() / channels, params.stage.loop_secs);
            }
            stage_playhead_tx.write(stage.playhead());
        },
        err_fn,
        None,
    )?;

    stream.play()?;
    Ok((stream, sample_rate))
}
