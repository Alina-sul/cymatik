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
            ├─► mix ─► filter ─► amplifier(envelope) ─► master volume ─► speakers
 noise ─────┘
```

Read left to right:

1. **Oscillator** — generates the raw repeating tone (the pitch).
2. **Noise** — optionally mixes in some hiss.
3. **Filter** — removes/emphasizes certain frequencies (tone shaping).
4. **Amplifier + envelope** — controls the volume *over the life of a note* (fade
   in, fade out).
5. **Master volume** — the final overall level before it leaves for the speakers.

The controls on the right are grouped in exactly this order. cymatik is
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

## 8. Master volume

**Master** is the final overall volume, applied after everything else, right
before the sound goes to the speakers. It doesn't change the *tone*, just the
loudness of the finished result.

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
