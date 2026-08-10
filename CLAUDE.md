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
- **Phase E (each shape is a Voice) — done.** The stage engine is a **per-shape voice
  bank**: the amp/timbre grid + oscillator bank and the C0 `StageChain` are gone. Each
  `Shape` carries a full `VoiceParams`; the GUI ships a `StageSnapshot` (`[ShapeVoice; 16]`
  = params + loop-time span); the audio `StageVoices` runs one real `Voice` per slot, firing
  note-on/off as the playhead crosses each shape's X-span. **Length = note duration**
  (envelope plays over it, length ⇄ envelope coupling), **height = pitch**, and the **whole
  sound panel edits the selected shape's voice**. ⌥-drag resizes length + pitch-span,
  ⇧⌥-drag length + depth. (PRs #19, #20)
- **Phase E form→sound — done.** A shape's tone comes from `dsp/form.rs` and the drawn form
  *is* that voice rendered (look = sound). **roughness** = spectral tilt (`1/k^(2−r)`,
  `partial_amp`); **depth** (Z size) = partial count (`partials_for_depth`, 1..
  `MAX_FORM_PARTIALS`). Each drawn **wave-line = a distinct harmonic** at its **filtered**
  amplitude (`filtered_partials` via `Biquad::magnitude`); **drive** brightens + **sharpens**
  (tanh in `mesh::push_harmonic_surface`); **envelope** shapes each line's hull
  (`envelope_hull`); the **LFO** animates the form by exactly what it modulates in the sound
  (one shared `LfoTarget::modulation`; per-shape `Shape.lfo_phase` so rate changes don't
  jump). **✎ sketch** toggle (stage toolbar): play keyboard → shapes drop at pitch
  (`add_note_shape`). Reference: **`docs/visual-sound-mapping.md`** (every mapping + code
  pointers — edit there first). (PR #20)
- **Phase F (solid forms) — done.** Each shape starts as a **primitive = its base
  timbre family** (`dsp/form.rs` `Primitive` + `harmonic_family_weight`): ● orb =
  pure (overtones damped), ■ box = hollow (odd harmonics), ▲ pyramid = bright (all) —
  gating both the audio wavetable and the visuals. The wave-line stack is replaced by
  **displaced wireframe shells** (`mesh.rs` `push_primitive_shell` + `SurfaceMotion`):
  the primitive's surface rippled along its normals by the filtered partials (order k =
  harmonic k), enveloped along X, sharpened by drive, breathing with the amp LFO —
  provably inside the AABB (`RIPPLE_BUDGET`), so picking/resize stay honest. Toolbar =
  a 3-primitive palette; the Form panel group switches primitive; sketched notes are
  thin orbs; selection shows the AABB outline (resize bounds) + lattice; "↺ Reset
  controls" now re-syncs a shape's wavetable (`refresh_wave`).
- **Phase G (sculptable forms) — done.** **⌘-drag sculpts a shape's surface** into free,
  organic forms: `dsp/form.rs` `SculptField` (32×16 grid over the shell's (u = length,
  t = perimeter) chart; Gaussian `dab` brush, wrap in t) displaces the shell within its own
  `SCULPT_SHARE` of the AABB budget (`mesh.rs` `BASE/SCULPT/RIPPLE_SHARE`, still provably
  in-bounds). **Bumps become harmonics**: `sculpt_partials` projects the field's
  along-length repetition into added partials (position-invariant), feeding
  `wavetable_from_form` — a lumpy form audibly richer, live during the stroke. Brush anchor
  via `nearest_surface_anchor` (chart-grid nearest to the pick ray's AABB hit); pull/push
  sign follows the surface normal's on-screen direction. Form group gains `smooth`
  (relax); the selected shape's AABB outline shows only while ⌥ is held (clay, not cage).
- **Phase H (full solids + handle resize) — done.** Shapes are **lit solid shells**: the
  egui pass gains a depth attachment (`NativeOptions::depth_buffer = 24`, synced with
  `render3d::DEPTH_FORMAT`), a second TriangleList pipeline (`mesh.rs`
  `push_primitive_solid`: chart quad grids, per-vertex normals from grid neighbors,
  fixed-key-light lambert in `stage.wgsl`), the wire shell drawn faintly on top as ripple
  detail (`SOLID_INSET` beats z-fighting), muted = wireframe ghost, selection = brighter
  solid (interior lattice removed). **Resize = drag handles**: six octahedra on the
  selected shape's AABB faces (`Ray::closest_axis_param` + `Shape::resize_axis`, one
  truth shared with ⌥-drag; X still scales the envelope, Z the partials).
- **Phase I (literal envelope + angular lobes) — done.** The last two planned mappings:
  `envelope_hull(voice, note_secs)` draws the **gated envelope at real loop time**
  (note seconds = X-span × loop length; A→D→S inside the span, release rings past the
  right edge — `dsp/form.rs` `adsr_gated`); and **angular ripple lobes** — harmonic `k`
  displaces in `cos(k·θ)` standing-wave lobes around the cross-section as well as `k`
  humps along the length (`mesh.rs` `ripple_bases` + `ShellFrame::ripple_at`, tapered by
  the section radius so sphere poles / the pyramid apex stay pinned).
- **Next:** no planned mappings left (`docs/visual-sound-mapping.md` §Planned is empty) —
  future work is new scope, e.g. save/load a stage, WAV export (`hound` is staged), or
  richer lighting.
