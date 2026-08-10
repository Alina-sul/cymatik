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
| **Z** | front / back | **Richness.** A shape's *depth* is how many harmonics it stacks: a thin shape is a single pure tone, a deep one is dense with overtones. |

The shape's **tone comes from its form**, in two layers. Its **primitive** —
**● orb**, **■ box**, or **▲ pyramid**, chosen when you place it (and
changeable in the Form group) — is its base character: an orb sings pure and
round, a box sounds hollow (odd harmonics only, like a clarinet), a pyramid
sounds bright and buzzy (all harmonics, like a saw). On top of that, the
**Roughness** slider textures it — smooth = mellow, jagged = harsh.

And you *see* all of it: each shape is a **solid, softly lit body** in its
note's color, its surface **rippled by its own sound** (a faint wire mesh
rides the surface so the fine ripple detail stays crisp). Every harmonic
ripples the surface at its own rate — running both *along* the shape and in
standing-wave **lobes around it**, like the modes of a ringing bell — so more
depth means a busier surface, closing the filter smooths it, and drive
sharpens the ripples into hard edges. The envelope shapes the ripples along
the length at **real loop time**: a snappy 0.1-second attack on a long note is
a quick swell right at the left edge, and a note shorter than its attack
visibly never blooms. Bumps catch the light and dents fall into shadow; the
surface you see moving *is* the sound you hear.

**And you can sculpt it.** Hold **⌘ and drag on a shape's surface**: the clay
follows your pointer — drag outward to pull a bump, back to press a dent.
The primitive is just the starting lump; the crafted form is yours. And
because the form is the sound, **the bumps you sculpt become overtones you
hear**: ridges that repeat, say, three times along the shape's length feed
the third harmonic. A gnarled, lumpy form sounds richer; press **`smooth`**
(in the Form group) to relax the surface — and the tone — back toward the
plain form.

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

- **`+ ● orb` / `+ ■ box` / `+ ▲ pyramid`** — place a new shape (up to 16),
  each with its primitive's base tone: pure / hollow / bright.
- **`loop`** — seconds per sweep (0.5–8 s). Shorter = faster rhythm.
- **`level`** — the stage's volume in the overall mix.
- **`clear`** — remove every shape.
- With a shape selected: **mute** (silence one shape without deleting it — it
  turns into a faint hollow wireframe), **duplicate**, and **delete**. Its
  size and sound live in the right panel.

**Select a shape → the whole right panel edits it.** Click a bar and the entire
sound panel — **Oscillator, Filter, Envelope, Effects, …** — switches to editing
*that shape's voice*. Change its filter cutoff, its attack, its delay: it's a
full synth voice. Deselect (click empty space) and the panel goes back to the
live keyboard voice. Same controls you use for the synth, now shaping the block.

**Sketch a melody by playing.** Toggle **`✎ sketch`** in the stage toolbar, then
play the keyboard (computer keys or the on-screen piano): each note you play
drops a small pure orb at that pitch, where the playhead is. Play a phrase and it writes
itself onto the stage as a row of sounding shapes. Toggle it off and the
keyboard just plays the live voice.

With the mouse:
- **Click** a shape to select it — it brightens and grows **six small resize
  handles**, one floating off each face.
- **Drag** a shape to move it in the *time × pitch* wall — the everyday
  musical moves; **⇧-drag** moves it on the floor plane instead.
- **Drag a handle** to **resize** — each handle stretches exactly its axis:
  the side handles = length (a longer note), top/bottom = pitch span,
  front/back = depth (richness). While you drag, the shape's bounding box
  shows so you see what you're stretching. (**⌥-drag** and **⇧⌥-drag** still
  work as the keyboard shortcut for the same thing — ⌥ also shows the box.)
- **⌘-drag** (Command) to **sculpt** it — pull and push the surface into a
  free form; the bumps are audible as overtones.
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
