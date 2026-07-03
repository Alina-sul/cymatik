# Glossary

Quick, plain definitions of the recurring terms. Fuller explanations live in
[how-sound-works.md](how-sound-works.md) and
[how-visuals-work.md](how-visuals-work.md).

### Sound basics

- **Sample** — one number describing the sound's height at one instant. Sound is
  a long stream of these.
- **Sample rate (fs)** — how many samples per second (here **48,000 Hz**). Set by
  the soundcard.
- **Amplitude** — how big a wave is at an instant → how *loud*.
- **Frequency** — how *fast* a wave repeats, in hertz → how *high-pitched*.
- **Hertz (Hz)** — cycles (repetitions) per second. 440 Hz = 440 per second.
- **Pitch** — the perceived highness/lowness of a note; corresponds to frequency.
- **Timbre** — tone color: why two instruments at the same pitch and volume still
  sound different. Set by the waveform / harmonic content.
- **Octave** — a doubling of frequency (220 → 440 Hz). Sounds like "the same note,
  higher."
- **Cent** — 1/100 of a semitone (one piano key = 100 cents). Used for fine tuning
  (detune).
- **Decibel (dB)** — a ratio scale for loudness that matches perception. 0 dB =
  full scale (loudest represented); quieter = negative (−20, −40 …). Every −6 dB
  is roughly "half as loud" in amplitude.

### Synthesizer parts

- **Oscillator** — the source that generates the raw repeating tone (the pitch).
- **Waveform** — the shape of one repetition (sine / triangle / saw / square);
  determines timbre.
- **Noise** — random values instead of a repeating shape; a pitchless "shhh."
- **Filter** — removes or emphasizes frequencies. Types: **low-pass** (keep lows),
  **high-pass** (keep highs), **band-pass** (keep a band).
- **Cutoff** — the frequency where a filter starts acting.
- **Resonance (Q)** — a boost right at the cutoff; high Q "rings"/whistles.
- **Envelope / ADSR** — how a note's volume evolves: **Attack** (fade in),
  **Decay** (fall to sustain), **Sustain** (held level), **Release** (fade out
  after key-up).
- **Master** — the final overall output volume.
- **Monophonic** — one note at a time (cymatik plays the most recent key).
- **Subtractive synthesis** — start with a rich tone (saw) and shape it by
  *removing* frequencies with a filter + envelope.

### Measurement / visuals

- **Time domain** — viewing sound as height over time (the **oscilloscope**).
- **Frequency domain** — viewing sound as which frequencies are present (the
  **spectrum**).
- **FFT (Fast Fourier Transform)** — the tool that converts a slice of the wave
  into its frequency breakdown.
- **Fundamental** — the lowest/strongest frequency in a tone; the perceived note.
- **Harmonic / overtone** — extra frequencies above the fundamental at whole-number
  multiples; they enrich the timbre.
- **Bin** — one frequency step the FFT reports (here ≈ 23 Hz apart, = fs / N).
- **N** — the window size a measurement looks at (here **2048 samples**, ≈ 43 ms).
- **RMS** — a fair average of the wave's size over the window → perceived loudness.
- **Peak** — the single loudest sample in the window (always ≥ RMS).
- **Spectral centroid** — the "balance point" of the spectrum (average frequency
  weighted by strength) → perceived **brightness**.
- **Feature vector** — the small set of live measurements (freq, RMS, peak,
  centroid) that together describe the sound as numbers.
