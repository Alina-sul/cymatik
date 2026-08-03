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
| **Z** | front → back | **Depth**: currently visual (the form is swept across it). *Planned:* harmonic richness (see §Planned). |

---

## Mappings (current)

| # | Visual | → Sound | Where (code) | Rationale |
| --- | --- | --- | --- | --- |
| 1 | Shape **height** (center Y) | fundamental **pitch** | `render3d/scene.rs` `write_snapshot` → `pitch_bin` + `dsp/stage.rs` `bin_freq` | higher = higher note, quantized to semitones. |
| 2 | Shape **X position** | **when** it plays in the loop | `scene.rs` `write_snapshot` `x_span` → `dsp/stage.rs` `StageVoices::tick` gating | the playhead entering the shape's X-span is a note-on. |
| 3 | Shape **length** (X extent) | **note duration** | same as #2 (span width) | leaving the span is a note-off; a longer shape sustains longer. |
| 4 | Shape **length** ⇄ **envelope** | attack/decay/release scale with length | `scene.rs` `resize_length` (length→env) and `controls/sound/mod.rs` `ui` (env→length) | one truth, two directions: a longer form is a slower note. |
| 5 | **Roughness** (Form slider) | the shape's **waveform** (its outline) | `dsp/form.rs` `wavetable_from_roughness`, `scene.rs` `Shape::set_roughness` | smooth form = pure sine; jagged = harmonics toward a bright saw. |
| 6 | The whole **right panel** (osc/filter/env/fx/mix) | the selected shape's **voice** | `app.rs` `draw_right` → `controls/mod.rs` `right_column` → `controls/sound/mod.rs` `ui` | a shape is a full `Voice`; selecting it points the panel at it. |
| 7 | The **drawn wave** on the shape | the shape's **actual tone** (osc → filter → drive) | `dsp/form.rs` `render_tone_cycle`, `mesh.rs` `push_wave_lines`, `render3d/mod.rs` render loop | the form shows what you *hear*, not the raw table — so filter/drive/roughness visibly reshape it. |
| 7b | The form's **amplitude hull** along X | the **envelope** (ADSR) | `dsp/form.rs` `render_form_profile` + `adsr_hull` | the drawn tone is scaled by the envelope's hull across the length — attack rises, decay dips to sustain, release fades — so each envelope knob reshapes the form's outline. *(Hull is proportional, not literal loop-time.)* |
| 8 | The wave swept across **depth** (Z) | *(visual only for now)* | `mesh.rs` `push_wave_lines` (`WAVE_SLICES`) | makes the flat wave read as a 3D form. *Planned:* becomes harmonic depth (§Planned). |
| 9 | Shape **color** | (display only) its pitch, via the color map | `render3d/mod.rs` render loop → `colormap::color_for_freq` | ties the stage to the editable pitch→color map. |
| 10 | Shape **muted** | silenced (still drawn faint) | `scene.rs` `write_snapshot` (`present`), `mod.rs` `MUTED_ALPHA` | mute without deleting. |
| 11 | Play a note (**✎ sketch** on) | a shape appears at that pitch | `keyboard.rs` note-ons → `app.rs` update → `scene.rs` `add_note_shape` | author the stage by playing. |

Note: with each shape a single `Voice` at its center pitch, the shape's **Y
extent (height)** is currently *visual only* (it sets how tall the drawn form
is); pitch comes from the **center**, not the span.

---

## Planned mappings (agreed, not yet built)

Tracked here so the intent is explicit before code exists.

| Visual | → Sound | Idea |
| --- | --- | --- |
| Surface **wobble/ripple** along X | the **LFO** | the wave surface undulates over the note as the LFO modulates it. |
| **Depth (Z)** richness / extra wave-lines | **added harmonics** (a second wave) | "several waves together = richer sound": pushing the form deeper stacks partials, so a deeper/thicker form genuinely sounds fuller — the 3D-ness becomes *sonic*, not decorative. |

**North star:** *every* control in the right panel visibly reshapes the form,
because the form is the whole voice rendered.

---

## How to change a mapping

1. Edit the rule here (and its rationale).
2. Change the code at the listed location.
3. If it's a new axis/element, add a row; if removed, strike it.
4. Keep `docs/how-the-stage-works.md` (the plain-language guide) in sync.
