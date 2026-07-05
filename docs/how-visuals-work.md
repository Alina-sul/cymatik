# How the visuals work

This is the "sound microscope" side — everything on the **left**. It takes the
exact same stream of numbers going to your speakers and *shows* it to you two
different ways, plus a panel of live measurements. The `wave` and `spectrum`
views only *observe* the sound; a third view, `draw`, turns the same canvas into
an instrument you can sculpt (see §2b).

First, a key idea that the whole left side is built on.

---

## 1. Two ways to look at one sound

There are two completely different, equally valid ways to picture a sound:

- **Time domain** — the raw wiggly line: air-pressure height *as time passes*.
  This is the **oscilloscope**. It answers "what does the wave look like?"
- **Frequency domain** — a breakdown of *which pitches* are present and how
  strong each one is. This is the **spectrum**. It answers "what frequencies is
  this sound made of?"

They're two views of the same thing. The `wave` / `spectrum` toggle switches
between them. Learning to read both — and how a change shows up in each — is most
of the value here.

Where does the data come from? The audio engine copies each sample it sends to
the speakers into a shared buffer; every frame (~60×/sec) the visuals read the
most recent samples and draw/measure them. So you're always looking at the sound
from a fraction of a second ago — effectively live.

---

## 2. The oscilloscope (wave view)

This draws the **raw waveform**: the horizontal axis is **time** (a short slice,
left = older, right = newer), and the vertical axis is **amplitude** (how far the
speaker is pushed at that instant — up and down around a center line).

What you'll notice:

- **Louder = taller.** Raise Master or the oscillator level and the wave gets
  taller. Silence is a flat line on the center.
- **Higher pitch = more wiggles across the screen.** More cycles fit in the same
  time slice.
- **The waveform's *shape* matches the oscillator.** A sine is a smooth curve; a
  saw is a ramp with a sharp drop; a square is flat-high then flat-low. This is
  the clearest way to *see* what "waveform" means.
- **The filter rounds off shape.** A low-pass on a saw visibly smooths its sharp
  corners (sharp corners *are* high frequencies — removing them rounds the line).

The oscilloscope is great for *shape* and *loudness*, but it's poor at telling you
exactly which frequencies are present. For that, we switch views.

---

## 2b. The draw canvas (draw view) — sketch the sound

The `draw` view flips the oscilloscope around: instead of *showing* the wave the
synth produced, you **draw the wave yourself**, and the oscillator plays exactly
what you sketched. Drag across the canvas — left to right is one cycle of the
wave, up and down is amplitude — and the curve you leave *becomes* the
oscillator's shape (its **wavetable**). Pick a note and you hear your drawing;
pitch just controls how fast the oscillator reads through the cycle.

This is the first piece of the app's larger direction: **the shape is the
instrument.** A smooth arc sounds like a soft, rounded tone; jagged spikes add
harsh harmonics; a ramp sounds like a saw because a ramp *is* a saw. Everything
downstream — filter, envelope, drive, delay — still applies, so the drawn wave is
just the starting timbre you then shape with the rest of the synth. (Drawing
selects the `Draw` waveform in the Oscillator controls; switch back to
`Sine`/`Saw`/etc. any time to leave your drawing and return to it later.)

---

## 3. The spectrum (spectrum view) and the FFT

The **spectrum** answers "what frequencies make up this sound?" Here the
horizontal axis is **frequency** (low pitches on the left, high on the right) and
the vertical axis is **strength** (how much of that frequency is present).

### How you get a spectrum: the FFT

A remarkable mathematical fact: **any repeating wave can be rebuilt by adding
together plain sine waves** of different frequencies and strengths. A saw wave,
for instance, is a tall sine at its base pitch plus a whole series of quieter
sines at higher multiples.

The tool that takes a slice of the wiggly line and figures out "how much of each
frequency is in here" is the **FFT** (Fast Fourier Transform). cymatik runs an
FFT on the latest **N = 2048 samples** every frame and draws the result. You
don't need the math — just the idea: **FFT turns the time-domain wiggle into a
list of frequency strengths.**

### Reading the spectrum

- A **pure sine** shows a single spike at its pitch — it's made of exactly one
  frequency.
- A **saw or square** shows a spike at the base pitch (the **fundamental**, the
  perceived note) plus a series of smaller spikes above it at whole-number
  multiples. Those extra spikes are **harmonics** (or overtones) — they're what
  make the saw sound "richer" than the sine even at the same pitch.
- **The filter's effect is obvious here.** Sweep a low-pass cutoff down and watch
  the right-hand (high-frequency) spikes shrink away. Add resonance and a bump
  grows right at the cutoff frequency.
- **Noise** shows up as a rough carpet spread across *all* frequencies at once —
  that's what "no pitch" looks like.

### Two details about the axes

- **The horizontal axis is logarithmic** (each equal step to the right is a
  *doubling* of frequency, i.e. one octave). This matches how we hear pitch and
  keeps the musical low end from being crammed into a few pixels.
- **The vertical axis is in decibels (dB).** See the glossary, but briefly: dB is
  a *ratio* scale that matches how we perceive loudness. 0 dB is the loudest the
  system represents (full scale); quieter sounds are *negative* dB (−20, −40, …).
  It's compressed so both loud and very quiet parts are visible at once.

---

## 4. The "measurements" panel — the sound as numbers

Below the picture is a live readout of four numbers that describe the sound this
instant. This is the sound reduced to a few meaningful measurements — the same
data that will later drive colors and 3D shapes.

- **freq** (Hz, with the nearest musical note) — the **dominant frequency**: the
  single strongest pitch in the spectrum right now. For a clean note this is the
  fundamental; it's how the app knows you're playing, say, an A4.
- **rms** (dB) — **loudness**. RMS ("root mean square") is a fair average of the
  wave's size over the window — it tracks *perceived* volume better than a single
  instantaneous height would. Louder playing → higher (less negative) dB.
- **peak** (dB) — the **loudest single sample** in the window. Peak is always ≥
  RMS. The gap between peak and RMS tells you how "spiky" vs. "steady" a sound is
  (a sharp click has a high peak but low RMS; a steady tone has them close).
- **centroid** (Hz) — **brightness**. The spectral centroid is the "balance
  point" of the spectrum: the average frequency, weighted by how strong each
  frequency is. A dark, filtered sound has a *low* centroid; a bright, buzzy saw
  has a *high* one. Open the filter and watch the centroid climb.

These update continuously — play with the controls and watch which number each
one moves.

---

## 5. The formula panel — seeing the actual math

Under the measurements is a small panel showing the **formula** behind whichever
measurement you select, so the math is never a black box. For each one you get:

- a plain-language meaning,
- the textbook formula (the symbolic definition),
- a **"where" line** giving the actual constants it uses, and
- the current value.

Two constants appear in the formulas, and this is where they're defined:

- **N = 2048 samples** — the size of the window each measurement looks at (the
  most recent 2048 samples, about 43 milliseconds at 48 kHz). Bigger N = finer
  frequency detail but a slightly older snapshot.
- **fs = 48000 Hz** — the sample rate (samples per second), set by your
  soundcard.
- From those two: **bin = fs / N ≈ 23 Hz** — the spectrum's *resolution*. The FFT
  reports frequencies in steps ("bins") this far apart; the app interpolates
  between them to estimate the exact peak.

For example, the loudness formula reads `RMS = √( (1/N) · Σ x[n]² )` — in words:
"square every sample, average those over the N-sample window, take the square
root." The panel shows N = 2048 plugged in and the resulting dB value live.

---

## 6. Color — sound as color

The spectrum isn't just white bars — each frequency is **colored by its musical
note**. Under `🎨 colors` (top-left) there are **12 swatches**, one per pitch
class (C, C#, D … B). A bar's color comes from its note's swatch, and its
*brightness* from how loud that frequency is. Notes an octave apart share a color
(they're the same pitch class), so a bright note lights up the same hue wherever
it appears in the spectrum.

Why editable? Sound↔color is **personal** — there's no single "correct" mapping,
and it genuinely differs between people (especially synesthetes). So:

- **Edit** any swatch with the color picker — the spectrum recolors instantly.
- **Save** your mapping to a file and **Load** it back; **Reset** returns to the
  default hue wheel.
- The default is an even **OKLCh hue wheel** (a perceptual color space, so the 12
  hues look evenly spaced), and colors blend in **OKLab** rather than raw RGB so
  mixtures stay true rather than muddy.

This same mapping will later drive the 3D visuals and more.

## 7. A guided experiment

Hold one saw note and do this slowly, watching the left side each step:

1. **Wave view** — see the saw's ramp shape; note how tall it is.
2. Switch to **spectrum** — see the fundamental spike plus the harmonic stack to
   its right.
3. Sweep the **filter cutoff down** — watch the right-hand harmonics disappear in
   the spectrum, the waveform round off in wave view, and **centroid** drop in the
   numbers.
4. Add **resonance** — a bump grows at the cutoff in the spectrum.
5. Add **noise** — a rough carpet fills the whole spectrum floor.

By the end you'll be reading both pictures fluently and connecting every control
to what it does to the sound *and* the math.
