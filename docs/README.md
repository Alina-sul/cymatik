# cymatik — concept guide

These docs explain **what the app is doing** — in plain language, assuming no
background in audio, signal processing, or programming. They're about *concepts*,
not code: what each knob means, what you're hearing, and what the pictures on the
left are actually showing you.

cymatik is two things at once:

1. **A synthesizer** — it *makes* sound from scratch. You play notes (keyboard or
   the on-screen piano) and shape the tone with the controls on the right.
2. **A sound microscope** — it *measures and draws* that sound live, so you can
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
- **[glossary.md](glossary.md)** — quick one-line definitions of the recurring
  terms (Hz, dB, cents, amplitude, harmonic, FFT, …).

A good first experiment: open the app, hold one note, and slowly drag a single
control while watching both the picture and the numbers. Do that for each
control after reading its section here.

> These guides cover what's built so far (the synth engine and the 2D
> measurement/display). Later features — effects, 3D visuals, color mapping — get
> their own docs as they land.
