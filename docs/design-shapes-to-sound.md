# Design: shapes → sound (the re-centering)

> Status: **adopted.** Phase A (2D draw → sound) is built (PR #11), and the 3D
> reading this doc originally deferred is now decided: the **stage** model (§2,
> 2026-08-01). The roadmap in §5 reflects both.

## 1. The shift

cymatik was built synth-first: knobs generate sound, and the visuals *observe*
it. We're inverting that.

**The instrument is the shape.** You create forms — a drawn 2D waveform, a
sculpted 3D object — and *the form produces the sound*. The visualization isn't a
readout anymore; it's what you play. The synth (oscillator/filter/envelope/fx)
demotes to a **collapsible modifier** that colors and processes the
shape-generated source — present, optional, no longer the source.

Guiding lines:

- **Direct.** What the shape looks like is what the sound is like. Sculpting the
  form sculpts the sound.
- **Start in 2D, grow to 3D.** Draw a waveform → hear it. Then sculpt a 3D form →
  hear it. Same idea, one dimension up.
- **Several voices.** One canvas can hold more than one sound; layering builds a
  texture (this is where the looper and multi-shape ideas meet).
- **Cymatics only if real.** The Chladni shader is dropped. If cymatics returns,
  it's as *physically modeled* vibration, not a decorative pattern.

## 2. How a shape becomes sound

This is the core. We pick **B (the shape *is* the sound data)** as the through-line,
because it's direct and continues naturally from 2D to 3D. (The alternative, **C**
— vertices as knobs driving a bank of tones — stays on the table specifically for
the 3D step; see §4.)

### 2D — draw a waveform (wavetable synthesis)

- You draw **one cycle** of a wave on a canvas (a curve: amplitude per x).
- That curve becomes the oscillator's **wavetable** — the oscillator reads it at
  its phase instead of computing a fixed sine/saw/square. Pitch = how fast it
  reads through the table.
- So the drawn shape *is literally* the waveform. Everything downstream (filter,
  envelope, drive, delay, looper) still applies.
- This is well-understood, immediately audible, and settles the plumbing: a
  **shape → audio-thread** path.

### 3D — the stage (decided 2026-08-01)

Building Phase A settled the question, and the answer is neither of the two
candidates as written: not a sculpted-timbre surface, not bare
vertices-as-knobs. The 3D space is a **stage** — a fixed box in which you place
and shape objects, and *where* a shape sits is what it sounds like. Each axis
carries one musical meaning:

| Axis | Meaning |
|---|---|
| **Y** (height) | **Pitch** — log scale (semitones); a high shape is a high sound. |
| **X** (length) | **Time within a loop** — a playhead plane sweeps along X and wraps. |
| **Z** (depth) | **Timbre** — front = pure sine, back = bright: the voice morphs toward the *Phase A drawn wavetable*. |

**A shape sounds where the playhead crosses it.** The plane's cross-section with
each shape says what plays right now: the cross-section's height gives the
pitch(es), its vertical thickness a single tone vs. a cluster, its area the
loudness.

The musical vocabulary falls out directly:

- a **bar along X** — one sustained tone;
- a **tilted bar** — a glissando;
- **blobs at different X** — a melody;
- a **complex shape** — a chord / texture;
- **several shapes** — layered loops (the looper's natural 3D home).

Z is also where the two phases join: the wave you *draw* on the 2D canvas is the
timbre a shape reaches as you push it deeper into the stage.

## 3. Staying real-time safe

The audio thread never touches geometry. The GUI turns shapes into synthesis
data and ships them over a lock-free channel, exactly like today's params:

```
draw (GUI)  ──► wavetable [f32; 512] ──►(triple_buffer, in Params)──► audio thread
stage (GUI) ──► grid [time × pitch]  ──►(triple_buffer)─────────────► voice bank
```

- **2D (built, Phase A):** the drawn cycle travels inside `Params`
  (`VoiceParams::wavetable`, 512 samples — folded into the existing snapshot
  rather than a separate channel); `Osc::tick_wavetable` reads it with linear
  interpolation — allocation- and lock-free.
- **3D (Phase B):** the GUI rasterizes the scene into a fixed-size amplitude
  grid `[time_steps × pitch_bins]`, plus a timbre value per cell from Z — a
  spectrogram you sculpt. The audio thread scans the current time column and
  feeds a **fixed, bounded voice bank** (sine↔wavetable morph per voice). No
  allocation, no locks; the playhead position flows back audio→GUI so the
  visual plane stays in sync.
- **Polyphony is now in scope, bounded.** The stage inherently sounds several
  pitches at once; the voice bank's fixed size is the cap. The *live keyboard*
  voice stays monophonic as before.

## 4. What happens to the current app

| Piece | Fate |
|---|---|
| Oscillator | Gains a **wavetable** source (the drawn/sculpted wave). Fixed waveforms stay as presets. |
| Filter / envelope / drive / delay / LFO | Kept, as the **collapsible modifier** chain applied to the source. |
| Keyboard / gate | Kept — you still play pitches; the *timbre* now comes from the shape. |
| Looper | Kept — layers shape-made sounds; natural home for "several voices". |
| Measure / spectrum / math panel | Kept — still analyze the result. |
| Color map | Kept — colors the result and (later) the 3D form. |
| 2D scope | Becomes **editable**: the oscilloscope you can draw on. |
| 3D cymatics | **Dropped** (unless it returns as real physical modeling). |

## 5. Revised roadmap

Supersedes old Phases 7–9. Phases 0–6 (synth, display, looper, color) stay as the
supporting layer.

| # | Name | Deliverable |
|---|---|---|
| **A** ✅ | **2D draw → sound** | A draw canvas; the drawn cycle becomes a wavetable oscillator. Pure B. Immediately audible. (PR #11) |
| **B** ✅ | **3D stage → sound** | The stage (§2): **B0** wgpu viewport · **B1** placeable/editable bars + picking · **B2** scene→grid→voice-bank playback with the sweeping playhead · **B3** pitch-colored bars, 3D default, docs. Bounded polyphony arrived here. (PRs #13–16) |
| **C** | **Modifier UI + looper ties** | **C0** ✅ the synth's filter/drive/delay process the stage (PR #17) · **C1** ✅ collapsible controls column · **C2** per-shape settings (mute / level / duplicate / clear) · **C3** stage↔looper ties (own design-first PR). |
| **D** | **Author the stage from the panel** | The big unification (§7): the keyboard + synth controls become tools for *building* shapes — play-to-place, waveform-per-shape, freeform shapes — not a parallel voice. |
| **E** | **Realism (optional)** | Physical/modal synthesis — the form's geometry sets its resonances. Real cymatics could live here. |

## 6. Open questions (decide as we go)

1. ~~3D reading: B or C?~~ **Decided (2026-08-01): the stage** (§2) — placement
   in a defined space *is* the sound; supersedes both earlier readings.
2. ~~Polyphony.~~ **Decided: in scope, bounded** — a fixed voice bank for the
   stage; the live keyboard voice stays monophonic.
3. ~~Wavetable length / interpolation.~~ Settled in Phase A: 512 samples,
   linear interpolation.
4. ~~Seamless 2D loop.~~ Handled in Phase A (the table wraps by construction).
5. **Interaction for shaping** — which primitives first (bars? blobs? free
   forms), drag handles vs. vertex editing, snapping Y to semitones and X to
   beats.
6. **Grid resolution** — how many time steps and pitch bins; free pitch vs.
   semitone-quantized.
7. **Voice-bank size** — 8? 16? Governed by what stays comfortably real-time.
8. ~~Loop length & tempo~~ **Settled in B2:** a per-stage `loop` control
   (0.5–8 s/sweep), independent of the looper for now (a tie-in is C3).

## 7. The unification: author the stage from the panel (Phase D)

> Direction agreed 2026-08-03. Not built yet; captured so the earlier phases
> don't paint us into a corner.

Today the app still has **two sound worlds**: the *stage* (shapes → sound) and
the *live keyboard voice* (plays on top; C0 made the synth a modifier over the
stage, but the keyboard is still a separate instrument). The goal is to collapse
them — **the right-hand panel becomes the surface for authoring and shaping the
stage**, not a parallel voice. Concretely:

- **Play a note → place its shape.** Pressing a key spawns a bar on the stage:
  Y from the note's pitch, X at the live playhead ("record where the sweep is
  now"), length growing while the key is held. Playing a melody *draws itself*
  onto the stage. The keyboard becomes a live shape-input device.
- **Waveform selector → the shape's timbre.** A bar created while `saw` is
  chosen *is* a saw bar. This generalizes the current Z axis (a sine↔drawn-
  wavetable morph) into the full waveform palette. Open: does each shape store
  its own `waveform`, and how does that coexist with the continuous Z morph —
  Z picks *between* the two endpoints, waveform picks *which* endpoints?
- **Click-hold (drone/gate) → sustained authoring.** With hold on, a placed
  shape keeps growing / sounding as you build, instead of a fixed length.
- **Draw / build shapes yourself.** Freeform shapes beyond bars — 2D sketched
  cross-sections, blobs, sculpted 3D forms — so the stage isn't only rectangles.
  (The 2D `draw` canvas already sketches the timbre wave; this extends "draw" to
  the *shapes* themselves.)

**Open decisions for Phase D (decide when we start it):**

1. **Record mode.** Does *every* keypress place a shape (littering the stage),
   or only in an explicit **record** mode / while a "capture" toggle is on? A
   toggle is almost certainly needed so the keyboard can still audition without
   committing.
2. **Note duration → bar length**, quantized to the grid's time columns or free?
3. **Waveform-per-shape vs. the Z morph** — coexist, or does per-shape waveform
   subsume Z? (Affects `Shape` + the rasterizer's `timbre` cell.)
4. **Freeform shape representation** — a per-shape occupancy mask in the grid
   vs. parametric primitives; how it stays RT-safe (still rasterizes to the same
   fixed grid, so the audio path is unchanged).
5. Does the **live voice survive** as its own thing, or fully fold into the
   stage (everything you play becomes shapes)?

None of this changes the audio contract: whatever the panel authors still
rasterizes into the same fixed `[time × pitch]` grid the `StageBank` already
plays, so the real-time path stays allocation- and lock-free.

---

**Next step:** Phase **C2** — per-shape settings (mute / level / duplicate /
clear), batched with C1. Then **C3** (stage↔looper) and **Phase D** (§7) each
get their own design-first PR.
