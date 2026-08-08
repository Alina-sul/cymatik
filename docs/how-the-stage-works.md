# How the stage works

The stage is cymatik's 3D view — and it's not a visualization. It's an
**instrument you compose in space**. You place shapes inside a box, a glowing
plane sweeps through it in a loop, and every shape *sounds* when the plane
passes through it. Nothing here reacts to sound; it *produces* sound.

This is the heart of the app's re-centering: instead of turning knobs to make a
tone, you build a small sculpture and listen to what it *is*.

---

## 1. The box: three axes, three musical meanings

The stage is a fixed box. Where a shape sits inside it decides everything about
how it sounds:

| Axis | Direction | Musical meaning |
| --- | --- | --- |
| **Y** | up / down | **Pitch.** Higher = higher note. The box spans four octaves (C2 at the floor to B5 at the ceiling), snapped to semitones — real notes, not arbitrary frequencies. |
| **X** | left / right (the long axis) | **Time.** The playhead plane sweeps from one end to the other and wraps around — one sweep is one loop. A shape's *horizontal position* is *when* it plays; its *length* is *how long*. |
| **Z** | front / back | Depth on the stage (position). |

The shape's **tone comes from its form**: the **Roughness** control (in the
right panel when a shape is selected) shapes its outline — a smooth, round form
sings as a pure sine; a jagged, spiky one grows harmonics toward a bright, harsh
tone. The waveform you see traced on the shape *is* the wave you hear.

So one shape reads as a sentence: *"play **this note** (height), starting
**here** and lasting **this long** (position and length), with **this tone**
(depth)."*

## 2. The vocabulary of shapes

Because position is music, geometry becomes composition:

- **A bar lying along X** — one sustained note.
- **A short bar** — a short note; several at different heights and positions —
  a **melody**.
- **Shapes stacked at the same X** — a **chord** (they sound together).
- **A tall shape** — a *cluster*: it covers several semitones at once and plays
  them all.
- **Many shapes** — layered loops. The whole stage is a little looping score
  you can walk around.

Every shape wears the **color of its note**, taken from your editable color map
(the same one that colors the spectrum). Move a bar up and down and you'll see
it change color as it crosses pitch classes — the stage and the 2D views speak
the same color language.

## 3. What the playhead actually plays

Each shape is a **complete synth voice** — the same engine the keyboard plays
(oscillator + filter + envelope + delay). The stage runs up to 16 of them at
once. As the sweeping playhead **enters** a shape it fires that voice's
note-on, and **leaves** fires its note-off — so the shape's **length is the
note's duration**, and its envelope (attack/decay/sustain/release) plays out
over that span. Its **height** sets the pitch. Its **voice settings** — the
right panel while it's selected — are its tone.

That's the whole mechanism: *each shape is a note with its own voice, gated by
its position in the loop*. There is no hidden sequencer; the "score" is the
shapes themselves.

## 4. The controls

In the toolbar above the stage:

- **`+ bar`** — place a new bar (up to 16 shapes).
- **`loop`** — seconds per sweep (0.5–8 s). Shorter = faster rhythm.
- **`level`** — the stage's volume in the overall mix.
- **`clear`** — remove every shape.
- With a shape selected: **length / height / depth** fields, a **vol** field and
  **mute** (silence one shape without deleting it — it stays faintly drawn),
  **duplicate**, and **delete**.

**Select a shape → the whole right panel edits it.** Click a bar and the entire
sound panel — **Oscillator, Filter, Envelope, Effects, …** — switches to editing
*that shape's voice*. Change its filter cutoff, its attack, its delay: it's a
full synth voice. Deselect (click empty space) and the panel goes back to the
live keyboard voice. Same controls you use for the synth, now shaping the block.

**Sketch a melody by playing.** Toggle **`✎ sketch`** in the stage toolbar, then
play the keyboard (computer keys or the on-screen piano): each note you play
drops a shape at that pitch, where the playhead is. Play a phrase and it writes
itself onto the stage as a row of sounding shapes. Toggle it off and the
keyboard just plays the live voice.

With the mouse:
- **Click** a shape to select it (it glows brightest).
- **Drag** a shape to move it in the *time × pitch* wall — the everyday
  musical moves; **⇧-drag** moves it on the floor plane instead.
- **⌥-drag** (Option) to **resize** it — wider = a longer note, taller = a
  wider pitch span. The toolbar's length/height/depth fields track the drag,
  and editing them resizes the shape.
- **Drag empty space** to orbit the camera; **scroll** to zoom.

## 5. How it fits the rest of the app

- The **keyboard synth** still plays live on top — the stage loops underneath
  it, like a band you jam over.
- The **control panel modifies the stage too**: the filter, drive, and delay
  knobs on the right process the stage's sound exactly as they process the
  live voice — close the filter and the whole sculpture darkens; add delay and
  it echoes. (The envelope and keyboard remain live-voice-only — a loop has no
  key press.)
- The **2D `draw` view** is the stage's tone shop: whatever cycle you sketch
  there is what shapes morph into as you push them back.
- The **scope, spectrum, and measurements** all show the *sum* of everything —
  place a chord on the stage and watch the spectrum sprout its notes, each in
  its mapped color.

> Deeper background: [how-sound-works.md](how-sound-works.md) explains what a
> sine, a semitone, and timbre are; [how-visuals-work.md](how-visuals-work.md)
> covers the 2D views the stage sums into.
