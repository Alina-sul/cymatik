# `dsp/` — hand-written DSP primitives

Every signal-processing primitive in cymatik is written by hand here. No crate
that hides synthesis (e.g. `fundsp`, `rodio`) is used — the point of the project
is to understand sound by building it. These modules are **pure**: parameterized
only by sample rate, free of allocation and locks, and safe to drive directly
from the real-time audio callback.

## Modules

| File | What it is | Key types |
| --- | --- | --- |
| `config.rs` | **Base sound configuration** — central tweakable defaults + parameter ranges. Start here to reshape the default voice. | `DEFAULT_*`, `*_MIN`/`*_MAX` consts |
| `osc.rs` | Phase-accumulator oscillator: four naive (non-band-limited) waveforms plus a drawn `Wavetable` (linear-interpolated, read via `tick_wavetable`). | `Osc`, `Waveform` (sine/triangle/saw/square/wavetable) |
| `noise.rs` | White noise from an xorshift32 PRNG (no `rand`). | `Noise` |
| `env.rs` | Gated ADSR amplitude envelope, linear segments, live-adjustable times. | `Adsr`, `AdsrParams` |
| `filter.rs` | RBJ-cookbook biquad (low/high/band-pass), Direct Form II Transposed, cutoff + resonance. | `Biquad`, `FilterType` |
| `fx.rs` | Waveshaper drive (soft-clip) + a delay line with feedback and mix. | `drive`, `Delay` |
| `lfo.rs` | Low-frequency oscillator + routing target (pitch/filter/amp). | `Lfo`, `LfoTarget` |
| `voice.rs` | One monophonic voice: `osc + noise → filter → drive → ADSR → tremolo → master → delay`, with LFO routing and smoothed amplitude params. | `Voice`, `VoiceParams` |
| `pitch.rs` | Pitch conversions shared with the GUI/input layer. | `midi_to_hz`, `cents_to_ratio`, `note_name` |
| `smooth.rs` | One-pole parameter smoother (click-free slider changes). | `Smoother` |
| `form.rs` | Form → sound: a shape's roughness (smooth↔jagged) sets its spectral tilt and its depth the partial count, generating one cycle of its waveform (its silhouette) — sine at 0, harmonics filling toward a bright saw at 1. Drives both the tone and the on-stage look. | `wavetable_from_form`, `filtered_partials`, `envelope_hull` |
| `stage.rs` | The stage (Phase E): **each placed shape is a full `Voice`**. The GUI ships a `StageSnapshot` (a fixed bank of `ShapeVoice` = a shape's `VoiceParams` + its loop-time span); `StageVoices` runs one real `Voice` per slot, firing note-on/off as the loop playhead enters/leaves each span — so a shape's length is its note duration, its height its pitch, and its whole voice (filter/env/delay) its tone. | `StageSnapshot`, `ShapeVoice`, `StageVoices`, `bin_freq` |

## Signal flow (one voice)

```
osc ──┐
      ├─► mix ─► filter ─► drive ─► × ADSR ─► × trem ─► × master ─► delay ─► out
noise ┘
lfo ──────► routed to: pitch / filter cutoff / amplitude (trem)
```

Control parameters arrive as a plain `VoiceParams` snapshot via
`Voice::set_params` (called once per audio block, where the filter coefficients
are refreshed); `Voice::process` then runs per sample.

## Real-time rules (enforced here)

- No allocation, no locks, no I/O, no `panic!`/`unwrap` that can fire.
- Coefficient recomputation (the only "expensive" work) happens per block, not
  per sample.

## Tests

These primitives are covered by the crate's integration tests under the
top-level [`tests/`](../../tests) directory — one file per primitive
(`osc.rs`, `noise.rs`, `env.rs`, `filter.rs`, `voice.rs`, `pitch.rs`). Run them
with `cargo test`.

## Roadmap (later phases)

Band-limiting (PolyBLEP) for the saw/square waveforms to reduce aliasing.
