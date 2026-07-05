# Design: shapes → sound (the re-centering)

> Status: **proposal, for discussion.** This document re-centers cymatik around
> *sculpting shapes to make sound*, and revises the roadmap accordingly. Nothing
> here is built yet; it exists to align before code.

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

### 3D — sculpt a form (decided at Phase B)

Two candidate readings, both keeping B's "shape is the sound" spirit:

- **Contour → wavetable.** A path/cross-section over the 3D surface is read as one
  cycle → wavetable. Sculpting the form reshapes the wave.
- **Surface → spectrum (additive).** The form's radius-by-direction becomes a set
  of harmonic amplitudes; bumps = partials. Sculpting adds/removes overtones.

Or **C — vertices as partials** (each corner = one tone's pitch+level; the shape
is a 3D mixer). We choose B-vs-C for 3D *after* building 2D, informed by how B
feels. The **doc's job is to keep that decision open, not make it now.**

## 3. Staying real-time safe

The audio thread never touches geometry. The GUI turns a shape into synthesis
data and ships it over a lock-free channel, exactly like today's params:

```
sculpt/draw (GUI) ──► wavetable [f32; N]  ──►(triple_buffer)──► audio thread
                      + synth params                            (reads, no alloc)
```

- The **wavetable** (one cycle, fixed length, e.g. 512 samples) travels GUI→audio
  in its own `triple_buffer` (kept out of `Params` so the per-frame copy stays
  small). The oscillator interpolates it — allocation- and lock-free.
- Synth params, gate, looper, etc. keep their existing channels.
- Several voices = several wavetables/params; polyphony becomes a real question
  here (currently a non-goal — revisit).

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
| **A** | **2D draw → sound** | A draw canvas; the drawn cycle becomes a wavetable oscillator (lock-free wavetable channel). Pure B. Immediately audible. |
| **B** | **3D sculpt → sound** | A seed primitive with grabbable vertices; sculpting reshapes the sound. Decide B-vs-C reading here. Movable/orbitable camera. |
| **C** | **Several voices + modifier UI** | Multiple shapes/voices; the synth chain becomes a collapsible modifier panel; layering ties into the looper. |
| **D** | **Realism (optional)** | Physical/modal synthesis — the form's geometry sets its resonances. Real cymatics could live here. |

## 6. Open questions (decide as we go)

1. **3D reading: B or C?** (Contour/surface = the sound, vs. vertices = tone
   knobs.) — deferred to Phase B.
2. **Polyphony.** Several voices implies more than one note at once — currently a
   non-goal. How far do we take it?
3. **Wavetable length / interpolation** (512? 1024? linear vs. cubic).
4. **Interaction for sculpting** — click-drag vertices, add/remove points, symmetry
   helpers; mouse-only or need modifier keys.
5. **Does the drawn 2D wave loop seamlessly?** (endpoints must meet to avoid a
   click each cycle — enforce or smooth.)

---

**Next step if this lands:** build **Phase A (2D draw → sound)** — the smallest
real slice of the new direction, and the one that proves the shape→audio path.
