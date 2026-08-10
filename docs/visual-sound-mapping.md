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
| **Z** | front → back | **Depth = richness**: the depth *extent* (`half.z`) sets how many partials (surface-ripple orders) the shape stacks — thin = a pure tone, deep = richer. |

---

## Mappings (current)

| # | Visual | → Sound | Where (code) | Rationale |
| --- | --- | --- | --- | --- |
| 1 | Shape **height** (center Y) | fundamental **pitch** | `render3d/scene.rs` `write_snapshot` → `pitch_bin` + `dsp/stage.rs` `bin_freq` | higher = higher note, quantized to semitones. |
| 2 | Shape **X position** | **when** it plays in the loop | `scene.rs` `write_snapshot` `x_span` → `dsp/stage.rs` `StageVoices::tick` gating | the playhead entering the shape's X-span is a note-on. |
| 3 | Shape **length** (X extent) | **note duration** | same as #2 (span width) | leaving the span is a note-off; a longer shape sustains longer. |
| 4 | Shape **length** ⇄ **envelope** | attack/decay/release scale with length | `scene.rs` `resize_length` (length→env) and `controls/sound/mod.rs` `ui` (env→length) | one truth, two directions: a longer form is a slower note. |
| 5 | **Roughness** (Form slider) | the shape's spectral **tilt** (`1/k^(2−r)`) | `dsp/form.rs` `partial_amp`, `scene.rs` `Shape::set_roughness` | smooth = mellow falloff, jagged = `1/k` (bright saw) — the *texture* on top of the primitive's family. |
| 5b | Shape **depth** (Z extent, `half.z`) | the **number of partials** (ripple orders) | `dsp/form.rs` `partials_for_depth` + `wavetable_from_form`, `scene.rs` `Shape::refresh_wave`, `Shape::partials` | thin = 1 partial (pure sine), deep = up to `MAX_FORM_PARTIALS` — a busier surface = richer sound. Resize depth with **⇧⌥-drag**. |
| 5c | The shape's **primitive** (● orb / ■ box / ▲ pyramid) | its base **timbre family** — *which* harmonics exist | `dsp/form.rs` `Primitive` + `harmonic_family_weight` (→ `wavetable_from_form`, `filtered_partials`), `scene.rs` `Shape::set_primitive`, toolbar palette + Form panel row | orb = pure/round (overtones damped), box = hollow (odd harmonics — the square family), pyramid = bright (all harmonics — the saw family). The silhouette *is* the waveform choice; roughness (#5) and depth (#5b) then texture and thicken it. |
| 6 | The whole **right panel** (osc/filter/env/fx/mix) | the selected shape's **voice** | `app.rs` `draw_right` → `controls/mod.rs` `right_column` → `controls/sound/mod.rs` `ui` | a shape is a full `Voice`; selecting it points the panel at it. |
| 7 | Surface **ripple order `k`** = a distinct **harmonic** | one partial of the tone | `dsp/form.rs` `filtered_partials`, `mesh.rs` `ripple_profile` + `push_primitive_solid`/`push_primitive_shell`, `render3d/mod.rs` render loop | the shape is a **lit solid shell** (with its wire mesh drawn faintly on top as ripple detail), displaced along its normals by the sum of its partials — order `k` ripples `k` humps along the length at its **filtered** amplitude. Closing the filter visibly smooths the surface; a box shell ripples only at odd orders (its family has no even ones). The lighting itself is presentational (a fixed key light) — it carries no sound information; the *displacement* does. |
| 7c | **Sharpness** of the ripples (round → hard-edged) | **drive** | `mesh.rs` `ripple_profile` → `dsp/fx::drive` (the same waveshaper the audio runs through) | drive both brightens (extra tilt, #7) *and* sharpens each ripple's edges — a driven form gets hard and spiky, by the amount actually heard. |
| 7b | The ripples' **amplitude hull** along X | the **envelope** (ADSR), at **literal loop time** | `dsp/form.rs` `envelope_hull` + `adsr_gated`, `render3d/mod.rs` (note seconds = X-span × loop length), `mesh.rs` ripple bases | the hull is the envelope's *actual* level over the note's real duration: a 0.1 s attack on a 4 s note is a quick rise at the left edge, and a note shorter than its attack visibly never reaches full level. Release isn't inside the span — it rings *after* the playhead leaves (heard past the shape's right edge), so the drawn span shows attack → decay → sustain only. |
| 7d | **Angular lobes** — ripples run *around* the form too | the same harmonic `k`, as `cos(k·θ)` lobes | `mesh.rs` `ripple_bases` + `ShellFrame::ripple_at` (lobe factor over the perimeter chart `t`), tapered by the cross-section radius (poles/apex stay pinned) | harmonic `k` displaces the surface in `k` standing-wave lobes around the cross-section as well as `k` humps along the length — surface modes, like a ringing bell — so a rich tone reads as a genuinely 3D texture, not a lengthwise corrugation. |
| 8 | **Business** of the surface (how many ripple orders) | the **partial count** (from #5b) | `mesh.rs` `push_primitive_shell` (`SurfaceMotion::count`) | more depth = more partials = a busier surface you see *and* hear. |
| 8b | The form **animates** with the LFO | the **LFO**, per target | `dsp/form.rs` `lfo_sample` → `dsp/lfo.rs` `LfoTarget::modulation` (shared with `voice.rs`), `render3d/mod.rs` render loop (phase on `Shape::lfo_phase`) | the form moves the way the LFO moves the *sound* — by exactly the same amount, since the audio and the drawing route through one `modulation`: **amp** → the whole shell breathes/dips toward its center (`SurfaceMotion::breath`; tremolo never boosts above rest), **pitch** → the ripples stretch/compress (vibrato), **filter** → the upper ripple orders swell/shrink. Phase accumulates by `rate·dt`, so changing the rate doesn't jump. Rate = how fast, depth = how far. |
| 9 | Shape **color** | (display only) its pitch, via the color map | `render3d/mod.rs` render loop → `colormap::color_for_freq` | ties the stage to the editable pitch→color map. |
| 10 | Shape **muted** | silenced (drawn as a faint wireframe, no solid) | `scene.rs` `write_snapshot` (`present`), `mod.rs` `MUTED_ALPHA` | mute without deleting — a hollow ghost of the form. |
| 11 | Play a note (**✎ sketch** on) | a **thin orb** appears at that pitch | `keyboard.rs` note-ons → `app.rs` update → `scene.rs` `add_note_shape` | author the stage by playing — a played key is a small, simple, pure form. |
| 12 | **Sculpted bumps** (**⌘-drag** pulls/pushes the surface) | **added harmonics** | `dsp/form.rs` `SculptField` + `sculpt_partials` → `wavetable_from_form`; brush in `render3d/mod.rs` (`DragSculpt`), drawn via `mesh.rs` `ShellFrame` | the crafted form is audible: sculpt content repeating `k` times along the length adds strength to harmonic `k` (position-invariant — *where* the bump sits doesn't matter, how often it repeats does). Sculpt harmonics bypass the family/depth gates: a bump you can see must sound, even on a thin shape or a box's even slot. `smooth` (Form group) relaxes the sculpt — and the tone — back toward the plain form. |

Note: with each shape a single `Voice` at its center pitch, the shape's **Y
extent (height)** is currently *visual only* (it sets how tall the drawn form
is); pitch comes from the **center**, not the span.

Sculpt caveats (v1, deliberate): drawn sculpt bumps are **not** filter-attenuated
on display — the *audio* filter still processes the sculpt harmonics for real
(the wavetable feeds the voice's filter chain), so the sound side is honest
automatically. The box/pyramid **end caps and base grids** carry no sculpt
(their chart is degenerate); only the lateral surfaces sculpt.

Selection & resize (display only, no sound meaning): the selected shape is drawn
**brighter** and gains **six resize handles** (small octahedra on its AABB
faces) — drag one to stretch that axis (X = length → envelope, #4; Y = pitch
span; Z = depth → partials, #5b). ⌥-drag still resizes, and holding ⌥ still
shows the AABB outline. The old interior selection lattice is gone (invisible
inside an opaque solid).

---

## Planned mappings (agreed, not yet built)

Tracked here so the intent is explicit before code exists.

*(All the originally-planned mappings are now built — see the current table.
Future refinements go here.)*

**North star:** *every* control in the right panel visibly reshapes the form,
because the form is the whole voice rendered.

---

## How to change a mapping

1. Edit the rule here (and its rationale).
2. Change the code at the listed location.
3. If it's a new axis/element, add a row; if removed, strike it.
4. Keep `docs/how-the-stage-works.md` (the plain-language guide) in sync.
