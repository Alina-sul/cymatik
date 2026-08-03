# cymatik — concept guide

These docs explain **what the app is doing** — in plain language, assuming no
background in audio, signal processing, or programming. They're about *concepts*,
not code: what each knob means, what you're hearing, and what the pictures on the
left are actually showing you.

cymatik is three things at once:

1. **A spatial instrument** — the 3D **stage**, where shapes you place *are* the
   music: height is pitch, length is time, depth is tone, and a looping playhead
   plays the sculpture you build.
2. **A synthesizer** — it *makes* sound from scratch. You play notes (keyboard or
   the on-screen piano) and shape the tone with the controls on the right.
3. **A sound microscope** — it *measures and draws* that sound live, so you can
   see what you're hearing. That's the left side: the moving line, the spectrum,
   and the numbers.

The whole point is the link between the two: **change the sound → watch the
picture and the numbers change.** That's how you build intuition for what terms
like "brightness," "harmonics," or "cutoff" actually mean.

## Where to start

- **[quickstart.md](quickstart.md)** — run it, play a note, and a one-glance map
  of every control. Start here, then keep it open as a cheat sheet.
- **[how-sound-works.md](how-sound-works.md)** — the synthesizer side. What sound
  is, how a computer makes it, and what every control on the right does.
- **[how-visuals-work.md](how-visuals-work.md)** — the microscope side. The
  oscilloscope, the spectrum, and every number in the "measurements" panel.
- **[how-the-stage-works.md](how-the-stage-works.md)** — the 3D stage: the box
  where placed shapes *are* the music (height = pitch, length = time, depth =
  tone), swept by a looping playhead.
- **[visual-sound-mapping.md](visual-sound-mapping.md)** — the precise reference
  for *every* visual↔sound mapping on the stage, with code pointers. Start here
  to change what a visual means or how it sounds.
- **[glossary.md](glossary.md)** — quick one-line definitions of the recurring
  terms (Hz, dB, cents, amplitude, harmonic, FFT, …).

A good first experiment: open the app, hold one note, and slowly drag a single
control while watching both the picture and the numbers. Do that for each
control after reading its section here.

> These guides track what's built: the synth engine, the 2D
> measurement/display, and the 3D stage. New features get their docs as they
> land.
