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
| **B** | **3D stage → sound** | The stage (§2): **B0** wgpu viewport (eframe wgpu backend, hand-written camera, the empty stage box) · **B1** placeable/editable shapes (bars/blobs, picking) · **B2** scene→grid→voice-bank playback with the sweeping playhead · **B3** integration, view toggle, docs, tests. Bounded polyphony arrives here. |
| **C** | **Modifier UI + looper ties** | The synth chain becomes a collapsible modifier panel over the stage's output; stage loops meet the looper; per-shape settings. |
| **D** | **Realism (optional)** | Physical/modal synthesis — the form's geometry sets its resonances. Real cymatics could live here. |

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
8. **Loop length & tempo** — is the X sweep a fixed period, a tempo control, or
   tied to the looper's loop length?

---

**Next step:** build **Phase B0 — the wgpu viewport** (eframe wgpu backend,
hand-written mat4 camera with orbit/zoom, the empty stage box in WGSL) on
`phase/B0-stage-viewport`. Sound arrives at B2; B0 only has to render and
orbit without touching the audio thread.
