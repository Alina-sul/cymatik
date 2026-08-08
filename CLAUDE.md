# CLAUDE.md — cymatik

Native **macOS desktop synthesizer + sound visualizer** in Rust. All DSP is **hand-written**
(no crate that hides synthesis); crates are allowed only for non-DSP plumbing (audio I/O, GUI,
FFT, ring buffers). The goal is to learn how sound works by building and **measuring** it, with
heavy emphasis on display, live measurement, generative 3D, and an editable color mapping.

> Full spec + phased plan: `.claude/memory/PLAN.md` (local, gitignored). Spec source:
> `~/Downloads/SPEC (4).md` (Hebrew). The spec calls the app "wavelab"; the project name is
> **cymatik**.

## Commands

| Task | Command |
| --- | --- |
| Build | `cargo build --release` |
| Run (interactive keyboard synth) | `cargo run --release` |
| Lint (as CI) | `cargo clippy --all-targets -- -D warnings` |
| Format | `cargo fmt` |
| Test | `cargo test` |

Requires the Rust toolchain (`~/.cargo/env`, sourced from `~/.zshenv`). CI (`.github/
workflows/ci.yml`) runs fmt + clippy + test on every push to `main` and every PR.

## Layout

Library + thin binary. `src/lib.rs` exposes the crate (`run()` wires audio + input); `src/
main.rs` is a one-liner. The testable core (`dsp/`, `params`) and the app plumbing (`audio/`,
`input`) all live in the library so the integration tests under `tests/` can exercise the DSP.

- `src/dsp/` — hand-written primitives (`osc`, `noise`, `env`, `filter`, `voice`, `pitch`,
  `smooth`, `stage` — the stage's grid + semitone oscillator bank) + `config.rs` (tweakable
  base sound constants); see `src/dsp/README.md`.
- `src/audio/` — cpal device setup (`mod.rs`) + the real-time render callback (`stream.rs`).
- `src/params.rs` — the `Params` snapshot sent GUI → audio via `triple_buffer`.
- `src/measure.rs` — FFT + feature vector (freq, RMS/peak dB, centroid); GUI-side, allocates
  (so it lives at the crate root, not in the RT-pure `dsp/`).
- `src/scope_buffer.rs` — audio→GUI sample ring (`ringbuf`) feeding the scope/spectrum.
- `src/looper.rs` — audio-thread `Looper` + `LooperControl` (GUI→audio) / `LooperState`
  (audio→GUI) snapshots; loop buffers allocated at construction, RT-safe process path.
- `src/colormap/` — editable sound→color map: `oklab.rs` (OKLab/OKLCh color math) + `mod.rs`
  (`ColorMap`: 12 pitch-class swatches, `color_for_freq`, hex save/load). GUI-side.
- `src/edge.rs` — `Edge`, a version-counter edge detector shared by the note trigger + looper.
- `src/gui/` — egui/eframe app, grouped by responsibility (left column = `visuals/`, right
  column = `controls/`, chrome = `style/`):
  - `app.rs` + `mod.rs` — the App (layout orchestration) and `run()`.
  - `controls/` — the right column: `mod.rs` (`right_column()` orchestration) + `knob.rs`
    (slider builder + `group`) + `keyboard.rs` (computer keys + piano) + `looper.rs` (mixer) +
    `sound/` (the control panel split per section: `oscillator`, `filter`, `envelope`,
    `effects`, `modulation`, `mixer`, with `mod.rs` hosting the drone toggle + shared
    `adsr_knobs`).
  - `style/` — `mod.rs` (dark/light theme) + `fonts.rs` (bundled fonts).
  - `visuals/` — `mod.rs` (view-mode toggle + left-column layout + shared polyline plot) +
    `scope.rs` (oscilloscope/spectrum) + `draw.rs` (draw-to-sound canvas: sketch one cycle →
    wavetable) + `math_panel.rs` (feature vector + formulas) + `colormap.rs` (swatch editor) +
    `render3d/` (the 3D stage: raw wgpu/WGSL viewport, hand-written camera/picking math,
    scene + rasterization; see its README).
- `tests/` — one integration-test file per DSP primitive, plus `measure`, `render3d`, `stage`.
- `docs/` — plain-language **concept guides** (no code): how the sound works, how the
  visuals/measurements work, and a glossary. Written for zero assumed background; keep them in
  sync as features land.

## Hard constraints (non-negotiable)

- **All DSP hand-written.** Forbidden: `fundsp`, `rodio` for sound generation, or any crate
  that hides oscillators/filters/envelopes.
- **Real-time audio callback is allocation- and lock-free.** No `Vec::new`/`Box`/`String`/
  `format!`, no `Mutex`/`RwLock`/blocking, no `println!`/I/O, no `panic!`/`unwrap` that can
  fire — inside the callback. Params reach the audio thread via a lock-free structure; recent
  output samples return to the GUI via a ring buffer.
- **Separation of concerns:** `dsp/` stays pure and unit-testable, independent of GUI/audio
  plumbing.
- **Monophonic live voice** for v1 (last note wins). The *stage* voice is boundedly
  polyphonic by design (one oscillator per semitone bin); free polyphony stays a non-goal.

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

- **Phase 0 (skeleton) — done.** cpal output open; clean A440 sine. (PR #1)
- **Phase 1 (primitives) — done.** Hand-written `dsp/`, library+bin split, tests/, CI. (PR #2)
- **Phase 2 (GUI) — done.** egui app, controls, keyboard + piano, theme, pink-purple accent,
  renamed to cymatik. (PR #3)
- **Phase 3 (display & measurement) — done.** Audio→GUI sample ring, `measure` (rustfft),
  scope + spectrum, read-only math panel. Plus a `docs/` concept guide. (PRs #4, #5)
- **Phase 4 (fx + LFO) — done.** `dsp/fx` (drive + delay), `dsp/lfo`, a per-note filter
  envelope, and a knob-builder controls refactor. (PR #6)
- **Phase 5 (looper) — done.** `looper` (audio-thread `Looper` + snapshots), mixer UI,
  summed under the live synth; plus an `Edge` edge-detector cleanup. (PR #7)
- **Phase 6 (color map) — done.** `colormap` (OKLab/OKLCh color math + editable
  12-swatch pitch-class map, hex save/load), spectrum colored per-frequency by the map,
  `gui/visuals/colormap` editor. (PR #8)
- **Pivot (2026-07-05).** The app re-centers on *shapes → sound*: you sculpt a shape and it
  makes the sound; the synth demotes to a modifier. Cymatics/3D-sphere dropped. Design doc:
  `docs/design-shapes-to-sound.md` (PR #10). New roadmap: Phase A (2D draw→sound), B (3D
  sculpt→sound), C (several voices + modifier UI), D (physical realism, optional).
- **Phase A (2D draw → sound) — done.** `Waveform::Wavetable` + `Osc::tick_wavetable`
  (linear-interpolated, seamless-loop), a per-voice drawn `wavetable` in `VoiceParams`, and a
  `draw` scope mode (`gui/visuals/draw.rs`) whose sketched cycle *is* the oscillator's wave.
  (PR #11)
- **Phase B design decided (2026-08-01).** The 3D reading is the **stage**: a fixed box where
  Y = pitch, X = loop time (sweeping playhead plane), Z = timbre (sine → drawn wavetable).
  Shapes sound where the playhead crosses them; bounded polyphony (fixed voice bank) enters
  scope for the stage voice. See `docs/design-shapes-to-sound.md` §2 + PR #12.
- **Phase B0 (wgpu stage viewport) — done.** eframe on the wgpu renderer; `gui/visuals/
  render3d/` with hand-written `Vec3`/`Mat4`/`OrbitCamera` and the wireframe stage box +
  floor grid via `egui_wgpu::CallbackTrait`. (PR #13)
- **Phase B1 (placeable shapes) — done.** `render3d/scene.rs` (`Shape`/`Scene`, 16-cap),
  hand-written ray picking (`pick_ray`, slab ray↔box, axis-plane drags); click select,
  drag = time×pitch plane, ⇧-drag = floor plane, toolbar add/resize/delete. (PR #14)
- **Phase B2 (the stage sounds) — done.** `dsp/stage.rs`: `StageGrid` (64 time × 48
  semitone cells, amp + timbre) rasterized from the scene each frame (own `triple_buffer`)
  and played by `StageBank` — one oscillator per bin under a loop playhead, sine ↔ drawn-
  wavetable morph per Z, one-pole cell smoothing; playhead flows audio→GUI and sweeps the
  viewport; `params.stage` (level, loop 0.5–8 s). (PR #15)
- **Phase B3 (integration polish) — done.** Bars tinted by their pitch's colormap swatch at
  full brightness (per-vertex color pipeline; selection shown as a soft interior lattice),
  staggered-arpeggio add defaults, 3D is the default view, `docs/how-the-stage-works.md`.
  (PR #16) **Phase B complete.**
- **Phase C0 (stage modifiers) — done.** `StageChain` in `dsp/stage.rs`: the stage voice
  runs through the synth's filter → drive → delay using the same `VoiceParams` the panel
  edits (the pivot's "synth demotes to a modifier" made audible); delay tails ring out
  after the stage empties. Envelope/keyboard stay live-voice-only. (PR #17)
- **Phase C1 + C2 (controls polish) — done.** C1: top-bar `⯇ controls` toggle hides the
  right column so the visuals fill the window. C2: per-shape `level` + `muted` on `Shape`,
  stage toolbar gains clear / duplicate / per-shape vol + mute. (PR #18)
- **Phase E (each shape is a Voice) — in progress.** Big rewrite of the stage engine: the
  amp/timbre grid + oscillator bank (`StageGrid`/`StageBank`) and the C0 stage-wide
  `StageChain` are **replaced** by a **per-shape voice bank**. Each `Shape` carries a full
  `VoiceParams`; the GUI ships a `StageSnapshot` (`[ShapeVoice; 16]` = params + loop-time
  span); the audio `StageVoices` runs one real `Voice` per slot, firing note-on/off as the
  playhead crosses each shape's X-span. So **length = note duration** (envelope plays over
  it), **height = pitch**, and the **whole sound panel edits the selected shape's voice**
  (`right_column` takes `Option<&mut VoiceParams>`; pitch/noise/drone hidden while editing a
  shape). **⌥-drag** in the viewport resizes a shape (length = duration, height = pitch
  span), synced with the toolbar size fields. Branch `phase/E1-shape-voices`. Design +
  memory: `stage-shape-as-voice`.
- **Phase E form→sound (roughness) — in progress.** `dsp/form.rs`
  `wavetable_from_form`: a shape's `roughness` (0 smooth → 1 jagged) sets its spectral tilt
  and its depth the partial count, generating one cycle of its waveform (sine → bright saw);
  `Shape::set_roughness` / `refresh_wave` regenerate `voice.wavetable`.
  A "Form" group (Roughness slider) replaces the waveform picker for shapes; the shape's
  harmonics are traced on its box in the viewport (`mesh::push_harmonic_surface`, one
  wave-line per partial) so its look = its tone. LFO routing lives in one place
  (`LfoTarget::modulation`) so the drawn animation matches the audio exactly.
  **Sketch mode:** a `✎ sketch` toggle in the stage toolbar (`StageView.sketch`); while on,
  keyboard/piano note-ons place a shape at that pitch via `Scene::add_note_shape`
  (`process_key_events` returns note-ons again). Branch `phase/E-form-roughness`. Next:
  shape-type palette (orb/crystal/…).
