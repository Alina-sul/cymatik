# Visual ↔ sound mapping (the stage)

**Single source of truth** for how a shape on the 3D stage becomes sound, and
how sound is drawn back as the shape. If you want to change *what a visual means*
or *how it sounds*, start here: each mapping lists the rule, the rationale, and
the exact code that implements it. Update this file whenever a mapping changes.

Guiding principle: **the form is the sound.** A shape isn't a container for a
sound — its geometry *is* the note (pitch, timing, tone), and what you see drawn
is the actual signal you hear.

---

## Axes

| Axis | Direction | Means |
| --- | --- | --- |
| **X** | left → right (long axis) | **Time**: *where* in the loop the note plays, and (its length) *how long*. |
| **Y** | down → up | **Pitch**: semitone bins, C2 (floor) → B5 (ceiling). |
| **Z** | front → back | **Depth = richness**: the depth *extent* (`half.z`) sets how many partials/wave-lines the shape stacks — thin = one line = a pure tone, deep = several = richer. |

---

## Mappings (current)

| # | Visual | → Sound | Where (code) | Rationale |
| --- | --- | --- | --- | --- |
| 1 | Shape **height** (center Y) | fundamental **pitch** | `render3d/scene.rs` `write_snapshot` → `pitch_bin` + `dsp/stage.rs` `bin_freq` | higher = higher note, quantized to semitones. |
| 2 | Shape **X position** | **when** it plays in the loop | `scene.rs` `write_snapshot` `x_span` → `dsp/stage.rs` `StageVoices::tick` gating | the playhead entering the shape's X-span is a note-on. |
| 3 | Shape **length** (X extent) | **note duration** | same as #2 (span width) | leaving the span is a note-off; a longer shape sustains longer. |
| 4 | Shape **length** ⇄ **envelope** | attack/decay/release scale with length | `scene.rs` `resize_length` (length→env) and `controls/sound/mod.rs` `ui` (env→length) | one truth, two directions: a longer form is a slower note. |
| 5 | **Roughness** (Form slider) | the shape's spectral **tilt** (`1/k^(2−r)`) | `dsp/form.rs` `partial_amp`, `scene.rs` `Shape::set_roughness` | smooth = mellow falloff, jagged = `1/k` (bright saw) — the *character* of the partials the depth stacks. |
| 5b | Shape **depth** (Z extent, `half.z`) | the **number of partials** (wave-lines) | `dsp/form.rs` `partials_for_depth` + `wavetable_from_form`, `scene.rs` `Shape::refresh_wave`, `Shape::partials` | thin = 1 partial (pure sine), deep = up to `MAX_FORM_PARTIALS` — several waves = richer sound. Resize depth with **⇧⌥-drag**. |
| 6 | The whole **right panel** (osc/filter/env/fx/mix) | the selected shape's **voice** | `app.rs` `draw_right` → `controls/mod.rs` `right_column` → `controls/sound/mod.rs` `ui` | a shape is a full `Voice`; selecting it points the panel at it. |
| 7 | Each **wave-line** = a distinct **harmonic** | one partial of the tone | `dsp/form.rs` `filtered_partials`, `mesh.rs` `push_harmonic_surface`, `render3d/mod.rs` render loop | line `k` draws the k-th harmonic (k humps) at its **filtered** amplitude — closing the filter shrinks the upper lines, roughness/depth set their strength/count. |
| 7c | **Sharpness** of the wave-lines (round → square) | **drive** | `mesh.rs` `push_harmonic_surface` → `dsp/fx::drive` (the same waveshaper the audio runs through) | drive both brightens (extra tilt, #7) *and* sharpens each line's edges — a driven form gets hard and spiky, by the amount actually heard. |
| 7b | Each line's **amplitude hull** along X | the **envelope** (ADSR) | `dsp/form.rs` `envelope_hull` + `adsr_hull`, `mesh.rs` `push_harmonic_surface` | every harmonic line is scaled along the length by the envelope hull — attack rises, decay dips to sustain, release fades. *(Proportional, not literal loop-time.)* |
| 8 | **Number** of wave-lines (depth-slices) | the **partial count** (from #5b) | `mesh.rs` `push_harmonic_surface` (`count` arg) | more depth = more partials = more lines you see *and* hear. |
| 8b | The form **animates** with the LFO | the **LFO**, per target | `dsp/form.rs` `lfo_sample` → `dsp/lfo.rs` `LfoTarget::modulation` (shared with `voice.rs`), `render3d/mod.rs` render loop (phase on `Shape::lfo_phase`) | the form moves the way the LFO moves the *sound* — by exactly the same amount, since the audio and the drawing route through one `modulation`: **amp** → the whole form dips (tremolo never boosts above rest), **pitch** → the humps stretch/compress (vibrato), **filter** → the upper lines swell/shrink. Phase accumulates by `rate·dt`, so changing the rate doesn't jump. Rate = how fast, depth = how far. |
| 9 | Shape **color** | (display only) its pitch, via the color map | `render3d/mod.rs` render loop → `colormap::color_for_freq` | ties the stage to the editable pitch→color map. |
| 10 | Shape **muted** | silenced (still drawn faint) | `scene.rs` `write_snapshot` (`present`), `mod.rs` `MUTED_ALPHA` | mute without deleting. |
| 11 | Play a note (**✎ sketch** on) | a shape appears at that pitch | `keyboard.rs` note-ons → `app.rs` update → `scene.rs` `add_note_shape` | author the stage by playing. |

Note: with each shape a single `Voice` at its center pitch, the shape's **Y
extent (height)** is currently *visual only* (it sets how tall the drawn form
is); pitch comes from the **center**, not the span.

---

## Planned mappings (agreed, not yet built)

Tracked here so the intent is explicit before code exists.

*(All the originally-planned mappings are now built — see the current table.
Future refinements go here.)*

- **Per-target LFO visuals** — pitch-LFO could bend the wave's frequency
  (vibrato), filter-LFO its brightness, instead of the shared amplitude ripple.
- **Literal loop-time envelope** — scale the hull to the note's real duration
  (span × loop length) rather than a proportional A/D/S/R.

**North star:** *every* control in the right panel visibly reshapes the form,
because the form is the whole voice rendered.

---

## How to change a mapping

1. Edit the rule here (and its rationale).
2. Change the code at the listed location.
3. If it's a new axis/element, add a row; if removed, strike it.
4. Keep `docs/how-the-stage-works.md` (the plain-language guide) in sync.
