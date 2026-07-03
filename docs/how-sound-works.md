# How the sound works

This is the synthesizer side of cymatik — the part that *makes* sound. We build
up from "what is sound" to what every control on the right does.

---

## 1. What sound actually is

Sound is **vibration travelling through air**. Something wiggles back and forth
(a speaker cone, a guitar string, your vocal cords), it pushes and pulls on the
air, and that pattern of pressure changes reaches your ear. Faster wiggling = a
**higher pitch**; bigger wiggling = **louder**.

If you plotted the air pressure at one point over time, you'd get a wiggly line
going up and down around a resting level. **That wiggly line is the sound.** The
oscilloscope on the left is literally drawing it (more in the visuals doc).

Two words we'll use constantly:

- **Frequency** — how *fast* it wiggles, measured in **hertz (Hz)** = wiggles per
  second. 440 Hz means 440 back-and-forths every second. Higher Hz = higher pitch.
- **Amplitude** — how *big* each wiggle is. Bigger amplitude = louder.

---

## 2. How a computer makes sound

A computer can't move air directly, so it describes the wiggly line as a long
list of **numbers**. Each number is the height of the line at one instant, called
a **sample**. The soundcard reads these numbers ~**48,000 times per second** (the
**sample rate**) and moves the speaker to match. 48,000 snapshots a second is
enough to reproduce any pitch a human can hear.

So cymatik's job as a synth is simple to state: **produce the right stream of
numbers, 48,000 per second.** Everything below is about *how it decides* each
number.

That stream is produced in a special piece of code called the **audio callback**,
which the soundcard calls over and over asking "give me the next batch of
samples." It has to keep up in real time — if it's ever late, you hear a click or
a gap.

---

## 3. The signal chain (the big picture)

cymatik builds each note by passing a signal through a chain of stages. Think of
it like a small pedalboard: a raw tone goes in one end, gets shaped stage by
stage, and comes out as the final sound.

```
 oscillator ┐
            ├─ mix ─ filter ─ drive ─ amp(envelope) ─ tremolo ─ master ─ delay ─► speakers
 noise ─────┘
 LFO ─────────────► wiggles pitch / filter cutoff / amplitude (an automatic hand)
```

Read left to right:

1. **Oscillator** — generates the raw repeating tone (the pitch).
2. **Noise** — optionally mixes in some hiss.
3. **Filter** — removes/emphasizes certain frequencies (tone shaping).
4. **Drive** — a waveshaper that adds harmonics/distortion (§8).
5. **Amplifier + envelope** — controls the volume *over the life of a note* (fade
   in, fade out).
6. **Master volume** — the final overall level.
7. **Delay** — echoes the finished sound (§9).

Off to the side, the **LFO** (§10) is an automatic hand that slowly wiggles the
pitch, filter, or volume for you.

The controls on the right are grouped in roughly this order. cymatik is
**monophonic** — it plays **one note at a time** (the most recent key wins). That
keeps things simple to learn; playing chords is a deliberate non-goal for now.

Now each stage in detail.

---

## 4. Oscillator — the raw tone

The **oscillator** is the sound source. It produces a shape that repeats over and
over; how many times it repeats per second is the pitch.

The four waveforms, one cycle each (the middle line is silence; up = pushing the
speaker out, down = pulling it in):

```
 sine — smooth          triangle — peaks
      __                    /\        /\
     /  \      /\          /  \      /  \
  --/----\----/--       --/----\----/----\--
          \__/               \  /      \  /
                              \/        \/

 saw — ramp + drop       square — flat high/low
    /|   /|   /|            __        __
   / |  / |  / |           |  |      |  |
  /--|-/--|-/--|-        --|  |------|  |--
     |/   |/   |/              |____|  |____
```

The smoother the shape, the "purer"/mellower it sounds; the sharper the corners,
the brighter/buzzier (sharp corners = lots of high frequencies).

- **Waveform** — the *shape* of one repetition. Same pitch, same loudness, but a
  different waveform sounds different — that difference is called **timbre** (tone
  color). cymatik has four classic shapes:
  - **Sine** — the purest possible tone, a smooth single hum. No extra
    frequencies, just the one. Sounds soft/round (like a tuning fork).
  - **Triangle** — slightly richer than a sine, still fairly mellow.
  - **Saw** (sawtooth) — bright and buzzy; contains *lots* of extra frequencies.
    The classic "synth" sound.
  - **Square** — hollow and reedy (think old video games).
  On the spectrum view you'll *see* the difference: a sine is a single spike, a
  saw is a spike plus a tall stack of smaller spikes.
- **Frequency** — the pitch, in Hz. This is the note. The slider is *logarithmic*
  because pitch is perceived that way: going from 100→200 Hz sounds like the same
  "distance" as 200→400 Hz (each doubling is one octave up).
- **Detune** — a fine tuning offset measured in **cents**. 100 cents = one
  semitone (one piano key); the range here is ±50 cents = up to half a key. Small
  detune is used to make a sound feel slightly "wider" or deliberately out of
  tune. At 0 it does nothing.
- **Level** — how loud the oscillator is *within the mix* (before the filter and
  envelope). Turn it down and bring up Noise level to hear noise on its own.

---

## 5. Noise — hiss and breath

**Noise** is the opposite of a pure tone: instead of a repeating shape, it's a
*random* value every sample. It has no pitch — it's the "shhh" of static, wind,
or breath. It's used to add texture (a breathy flute, a snare-like crack, wind).

- **Level** — how much noise is mixed in alongside the oscillator. At 0 there's
  none; turn it up and the tone gets grainy/airy.

The oscillator and noise are **added together** before the next stage — that's
the "mix" box in the diagram.

---

## 6. Filter — tone shaping

A **filter** removes or emphasizes parts of the sound based on frequency. It's
the "tone" control, but much more powerful than the bass/treble knob on a stereo.
The key setting is the **cutoff** — the frequency where the filter starts acting.

- **Type** — which frequencies get through:
  - **Low-pass** (low) — lets *low* frequencies through, removes highs above the
    cutoff. Makes the sound darker/muffled. (The most common synth filter.)
  - **High-pass** (high) — lets *high* frequencies through, removes lows. Makes
    the sound thinner/tinnier.
  - **Band-pass** (band) — lets through only a *band* around the cutoff, removing
    both lows and highs. Sounds nasal/telephone-like.
- **Cutoff** — where the filter acts, in Hz (log slider, 20 Hz–18 kHz). On a
  low-pass, dragging cutoff *down* progressively removes the bright top end —
  you'll hear the sound get darker and see the high end of the spectrum roll off.
- **Resonance (Q)** — a *boost* right at the cutoff frequency. Low resonance =
  gentle. High resonance = a sharp emphasis that can "ring" or whistle at the
  cutoff, a very recognizable synth sound. On the spectrum you'll see a bump grow
  at the cutoff as you raise it.

Best way to feel it: hold a bright saw note, set the filter to low-pass, and
slowly sweep the cutoff up and down. That "wah" is the sound of subtractive
synthesis.

### Filter envelope — the automatic sweep

Doing that sweep by hand on every note would be impossible, so the filter has its
**own dedicated envelope** (the "Filter Env" group) that sweeps the cutoff
automatically each time you press a key. It's the single most characteristic
subtractive-synth sound — the *pluck that opens up bright and quickly closes*.

- **Amount** — how far (and which way) it moves the cutoff, in **octaves**.
  Positive opens the filter on attack; negative closes it. **0 = off.**
- **Attack / Decay / Sustain / Release** — the sweep's shape, exactly like the
  volume envelope below, but applied to the cutoff instead of the volume.

Try: low-pass, **Cutoff** low, **Filter Env Amount ~+3 oct**, a quick decay,
sustain 0. Now every note *snaps open then darkens* on its own. (The LFO's Filter
target does a *repeating* sweep; this envelope does a *once-per-note* sweep — they
can run together.)

---

## 7. Envelope (ADSR) — how a note evolves over time

A real instrument doesn't just switch on and off — a piano note *strikes* and
*fades*, a violin *swells*. The **envelope** shapes the note's volume from the
moment you press a key to after you release it. It has four stages, **A-D-S-R**
(volume on the vertical axis, time going right):

```
 vol
  1 |      /\
    |     /  \
sus |----/----\--------------\
    |   /      '----________'  \
    |  /       (sustain: held)   \
  0 |_/___________________________\____ time
       |  A  | D |      S        | R |
       ^key press                ^key release
```

- **Attack** — time to fade *in* to full volume after you press the key. Short
  attack = percussive/immediate (piano, pluck). Long attack = a slow swell (pad).
- **Decay** — after the peak, the time to fall to the *sustain* level.
- **Sustain** — the volume it *holds* at while you keep the key down. (This one is
  a level, not a time.)
- **Release** — after you *let go*, the time to fade back to silence. Short =
  abrupt stop; long = a lingering tail.

Together these let one oscillator sound like a plucked string (fast attack, zero
sustain, short release) or a soft pad (slow attack, high sustain, long release).
The **preset buttons** (pluck / pad / stab / swell) just set the four sliders to
useful starting shapes.

While a note plays, the envelope is multiplying the sound's volume moment by
moment — that's the "amplifier" stage in the chain.

---

## 8. Drive — distortion / harmonics

**Drive** is a *waveshaper*: it bends the signal through a curve that flattens the
peaks, which adds new harmonics and makes the sound grittier, warmer, or more
aggressive. At **amount 0** it's clean (does nothing); turn it up and a smooth
sine grows a buzzy edge — you'll see extra spikes appear in the spectrum and the
waveform's tops get squashed flatter. It's applied right after the filter.

## 9. Delay — echoes

**Delay** records the sound and plays it back a moment later, creating echoes.

- **Time** — the gap between echoes (up to 1 second).
- **Feedback** — how much of each echo is fed back in to echo *again*. Low =
  a single slap-back; high = a long repeating tail. (Capped below 1 so it always
  fades rather than runs away.)
- **Mix** — dry/wet balance. At **0 you hear no delay at all**; turn it up to
  blend the echoes in.

Delay sits at the very end, so it echoes the finished sound.

## 10. LFO — automatic movement

An **LFO** (low-frequency oscillator) is a slow wave — a few cycles per second,
below hearing — used not as sound but as an *automatic hand* that wiggles another
control for you. Instead of you dragging a knob back and forth, the LFO does it.

- **Target** — what it wiggles: **Off**, **Pitch** (vibrato — the note wavers up
  and down), **Filter** (an auto-wah — the cutoff sweeps), or **Amp** (tremolo —
  the volume pulses).
- **Rate** — how fast it wiggles (0.1–20 Hz).
- **Depth** — how far it pushes the target (0 = none).

Try Target = **Filter**, a slow Rate, high Depth, on a saw with the low-pass
open a bit — that's the classic hands-free filter sweep.

## 11. Master volume

**Master** is the final overall volume, applied near the end (before the delay).
It doesn't change the *tone*, just the loudness of the finished result.

## 12. Looper — record and layer

The **Looper** (top of the right column) records the live output into loop
channels and plays them back underneath what you play, so you can build up layers
by yourself.

- **● rec** — click to start recording the live sound into the next free channel;
  click again (**● stop**) to close the loop, which then plays on repeat.
- Each channel has: **▶ / ⏸** (play or stop it), a **volume** slider, **M**
  (mute), and **🗑** (delete). A channel shows its length in seconds.

The loops are summed *under* the live synth, so you can record a chord, start it
looping, then play a melody over the top — and record *that* into another
channel. There are 4 channels; each loop is independent (they don't force each
other to the same length). Saving loops to disk as audio files comes later.

---

## 9. Click-free changes (a small but important detail)

If a volume were to jump instantly from one value to another, you'd hear a
**click** (a sudden step in the wiggly line is itself a little pop). So when you
drag a level slider, cymatik doesn't apply the new value instantly — it slides
smoothly to it over a few milliseconds. That's why dragging Master or the levels
sounds smooth instead of crackly.

---

## 10. Putting it together

To make a sound from scratch, you're doing **subtractive synthesis**: start with
a raw, harmonically-rich tone (a saw), then *subtract* and *shape* with the
filter and envelope until it's what you want. Try this:

1. Waveform = **saw**, Frequency ~220 Hz. Hold a note — buzzy and bright.
2. Filter = **low-pass**, sweep **cutoff** down — it darkens.
3. Add a little **resonance** — a vocal "wah" appears at the cutoff.
4. Set the envelope to **pluck** — now it's a short, percussive stab.
5. Watch the oscilloscope and spectrum the whole time (see the visuals doc).

Every one of those moves has a visible and audible effect — that pairing is what
cymatik is for.
