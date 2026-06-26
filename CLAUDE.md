# CLAUDE.md — sound-vis

Native **macOS desktop synthesizer + sound visualizer** in Rust. All DSP is **hand-written**
(no crate that hides synthesis); crates are allowed only for non-DSP plumbing (audio I/O, GUI,
FFT, ring buffers). The goal is to learn how sound works by building and **measuring** it, with
heavy emphasis on display, live measurement, generative 3D, and an editable color mapping.

> Full spec + phased plan: `.claude/memory/PLAN.md` (local, gitignored). Spec source:
> `~/Downloads/SPEC (4).md` (Hebrew). The spec calls the app "wavelab"; the project name is
> **sound-vis**.

## Commands

| Task | Command |
| --- | --- |
| Build | `cargo build --release` |
| Run (plays N seconds, default 3) | `cargo run --release -- [seconds]` |
| Lint | `cargo clippy --release` |
| Format | `cargo fmt` |
| Test (DSP units) | `cargo test` |

Requires the Rust toolchain (`~/.cargo/env`, sourced from `~/.zshenv`).

## Hard constraints (non-negotiable)

- **All DSP hand-written.** Forbidden: `fundsp`, `rodio` for sound generation, or any crate
  that hides oscillators/filters/envelopes.
- **Real-time audio callback is allocation- and lock-free.** No `Vec::new`/`Box`/`String`/
  `format!`, no `Mutex`/`RwLock`/blocking, no `println!`/I/O, no `panic!`/`unwrap` that can
  fire — inside the callback. Params reach the audio thread via a lock-free structure; recent
  output samples return to the GUI via a ring buffer.
- **Separation of concerns:** `dsp/` stays pure and unit-testable, independent of GUI/audio
  plumbing.
- **Monophonic** for v1 (last note wins). Polyphony is a non-goal.

## Stack

Rust 2021 · `cpal` (CoreAudio) · `eframe`/`egui` (GUI, 2D painting) · `wgpu` via `egui-wgpu`
(raw 3D, WGSL — not three-d/bevy/nannou) · `rustfft` (spectrum/measurement) · `triple_buffer`
(params GUI→audio) · `ringbuf` (samples audio→GUI) · `hound` (WAV, later).

cpal note: in **0.18** `StreamConfig::sample_rate` is a plain `u32` (no `.0`), `Device` has no
`name()` (use its `Display` impl), and `build_output_stream` takes the config **by value**.

## Workflow

Per global `~/.claude/CLAUDE.md`: **one branch + PR per phase** (`phase/<n>-<slug>`), reviewed
before merge. **Never commit to `main`.** After each phase: `cargo run --release` +
`cargo clippy` must pass, and the phase acceptance criterion in `PLAN.md` must hold before
moving on.

## Status

- **Phase 0 (skeleton) — done.** cpal output open; clean A440 sine. Merged in PR #1.
- **Phase 1 (primitives) — in progress.** Hand-written `dsp/` (`osc` 4 waveforms, `noise`
  xorshift, `env` ADSR, `filter` RBJ biquad LP/HP/BP, `voice`), lock-free `params` atomics,
  terminal `input` (virtual piano + live controls). Audio thread renders the voice. 18 unit
  tests, clippy clean. Next: Phase 2 GUI (`eframe`/`egui`, sliders, `triple_buffer`).
