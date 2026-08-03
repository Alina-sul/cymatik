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
| **Z** | front / back | **Timbre** (tone color). At the front a shape sings as a pure sine — the plainest possible tone. Pushed toward the back it morphs into its **character waveform** (sine / triangle / saw / square, or the wave you drew on the 2D `draw` canvas). Front = clean, back = full character. Pick the character per shape in the toolbar, or set it before placing via the oscillator's waveform selector. |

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

Behind the scenes the stage is turned into a grid — think of a piece of graph
paper wrapped over the box's side: **64 time columns** across, **48 semitone
rows** up. A shape simply fills the cells it covers. This happens every frame,
so the sound updates the instant you move something.

The audio engine holds one tiny oscillator per semitone row — 48 of them.
As the playhead enters a column, each filled cell's oscillator fades in (a few
milliseconds, so there are no clicks) at that row's exact note frequency; empty
cells fade out. The cell also carries its shape's **depth**, which sets how far
that oscillator is morphed from a sine toward your drawn wave.

That's the entire mechanism: *geometry → grid → oscillators*. There is no
hidden sequencer — the "score" literally is the shape layout.

## 4. The controls

In the toolbar above the stage:

- **`+ bar`** — place a new bar (up to 16 shapes).
- **`loop`** — seconds per sweep (0.5–8 s). Shorter = faster rhythm.
- **`level`** — the stage's volume in the overall mix.
- **`clear`** — remove every shape.
- With a shape selected: **length / height / depth** fields, a **vol** field and
  **mute** (silence one shape without deleting it — it stays faintly drawn),
  **duplicate**, and **delete**.

**Play notes to place them (record mode).** Toggle **`⏺ record`** in the top bar,
then play the keyboard (computer keys or the on-screen piano): each note you
play drops a bar at that pitch, at wherever the playhead is right now, using the
currently selected oscillator waveform (so pick `saw` and play → saw bars). The
bar lands at the back of the stage so that tone is fully voiced. Play a little
phrase and it writes itself onto the stage as a row of bars. With record off,
the keyboard just auditions the live voice without placing anything.

With the mouse:

- **Click** a shape to select it (it glows brightest).
- **Drag** a shape to move it in the *time × pitch* wall — the everyday
  musical moves.
- **⇧ + drag** to move it in the *time × depth* floor — changing its tone.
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
