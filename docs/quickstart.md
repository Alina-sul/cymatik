# Quickstart

Get sound out of cymatik in two minutes, then keep this page open as a cheat
sheet while you read the concept guides.

---

## Run it

From the project folder, in a terminal:

```bash
cargo run --release
```

The first run compiles (a minute or two); after that it's instant. A window
titled **cymatik** opens. If you hear nothing, check your system volume and that
an output device is connected — the terminal prints the device it opened.

---

## Play a note

Two ways:

- **On-screen piano** — click the white keys in the right column.
- **Computer keyboard** — two rows, like a piano:

```
  lower octave (C4–B4), all keys:
     S D   G H J        ← black keys (sharps)
    Z X C V B N M       ← white keys

  upper octave (C5 and up), white keys:
    Q W E R T Y U
```

Full map: `Z`=C4 `S`=C#4 `X`=D4 `D`=D#4 `C`=E4 `V`=F4 `G`=F#4 `B`=G4 `H`=G#4
`N`=A4 (440 Hz) `J`=A#4 `M`=B4 · then `Q`=C5 `W`=D5 `E`=E5 `R`=F5 `T`=G5 `Y`=A5
`U`=B5.

Hold a key and it sustains; let go and it releases (that's the envelope at work).
Only **one note at a time** plays (most recent key wins).

---

## The controls (right column) at a glance

Every control is a slider with an editable number. **Double-click a slider to
reset it** to its default. Drag the divider between the two columns to resize.

| Group | Control | Range | What it does |
|---|---|---|---|
| **Oscillator** | Waveform | sine / triangle / saw / square | the tone's *timbre* (shape) |
| | Frequency | 20–2000 Hz | the *pitch* (overridden while a key is held) |
| | Detune | ±50 cents | fine tuning (100 cents = 1 semitone) |
| | Level | 0–1 | oscillator volume in the mix |
| **Noise** | Level | 0–1 | amount of pitchless hiss mixed in |
| **Filter** | Type | low / high / band | which frequencies pass |
| | Cutoff | 20–18000 Hz | where the filter acts |
| | Resonance | 0.1–25 | emphasis/ring at the cutoff |
| **Filter Env** | Amount | ±4 oct | auto-sweep the cutoff per note (0 = off) — the classic "pluck opens up" |
| | A / D / S / R | — | the sweep's shape (like the volume envelope, but on the cutoff) |
| **Envelope** | Attack | 0–2 s | fade-in time on key press |
| | Decay | 0–2 s | fall to the sustain level |
| | Sustain | 0–1 | held level while a key is down |
| | Release | 0–3 s | fade-out time after key release |
| | Presets | pluck / pad / stab / swell | quick envelope shapes |
| **Drive** | Amount | 0–1 | waveshaper distortion / harmonics (0 = clean) |
| **Delay** | Time | 0–1 s | gap between echoes |
| | Feedback | 0–0.9 | how much each echo repeats (longer tail) |
| | Mix | 0–1 | dry/wet balance (0 = no delay heard) |
| **LFO** | Target | off / pitch / filter / amp | what the auto-wiggle moves (vibrato / auto-wah / tremolo) |
| | Rate | 0.1–20 Hz | how fast it wiggles |
| | Depth | 0–1 | how strongly it modulates |
| **Master** | Volume | 0–1 | final overall loudness |
| — | Hold (drone) | on / off | keep sounding with no key held, to tweak hands-free |
| **Looper** | ● rec | — | record the live output into the next free loop (click again to stop) |
| | ▶ / ⏸ · M · vol · 🗑 | — | per loop: play/stop, mute, volume, delete |

---

## The display (left column)

- **view: 2D / 3D / both** — 3D is a placeholder for now; leave it on **2D**.
- **wave / spectrum** — switch between the oscilloscope (the wiggly line) and the
  spectrum (the frequency breakdown).
- **measurements + formula** — live numbers describing the sound (freq, loudness,
  brightness, …). See [how-visuals-work.md](how-visuals-work.md).

The **☀ / 🌙** button (top-right) toggles dark/light. The top strip shows the
current note, frequency, and a ● when sound is playing.

---

## First experiment (do this once)

1. Turn on **Hold (drone)** so a tone sustains hands-free.
2. Waveform = **saw**, Frequency ~220 Hz. Switch the display to **spectrum**.
3. Set Filter = **low-pass**, then slowly drag **Cutoff** down and back up — hear
   it darken/brighten and watch the high frequencies come and go.
4. Nudge **Resonance** up — a bump appears at the cutoff.
5. Turn off Hold, set the envelope preset to **pluck**, and play the keyboard.

Now read [how-sound-works.md](how-sound-works.md) and
[how-visuals-work.md](how-visuals-work.md) with the app open, trying each control
as you reach its section.
