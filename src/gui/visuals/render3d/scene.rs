//! The stage scene: the shapes placed in the box (Phase B1) and their
//! rasterization into the time × pitch sound grid (Phase B2). Pure geometry +
//! bookkeeping — rendering stays in `mod.rs`.

use super::camera::{Ray, Vec3};
use super::mesh::{HALF_X, HALF_Y, HALF_Z};
use crate::dsp::config;
use crate::dsp::form::{Primitive, SculptField, partials_for_depth, wavetable_from_form};
use crate::dsp::osc::Waveform;
use crate::dsp::stage::{ShapeVoice, StageSnapshot, bin_freq};
use crate::dsp::voice::VoiceParams;

/// Maximum number of shapes on the stage. Chosen to match the bounded voice
/// bank planned for Phase B2 (one sounding shape per voice, worst case).
pub const MAX_SHAPES: usize = 16;

/// A new bar's half-extents: long along X (time) — a sustained tone.
pub const DEFAULT_HALF: Vec3 = Vec3::new(0.55, 0.15, 0.25);

/// A sketched (played) note's half-extents: a short event in time, one semitone
/// tall (so its center reaches every pitch bin exactly), modest depth.
const NOTE_HALF: Vec3 = Vec3::new(0.16, 0.02, 0.22);

/// Half-extent limits when resizing, per axis. The min is ~one pitch bin so a
/// sketched note can sit centered on the lowest/highest semitone.
pub const HALF_RANGE: (f32, f32) = (0.02, 1.0);

/// One placed shape — a full synth voice in space (Phase E).
///
/// The geometry is the music: **X = when it plays and how long** (its length is
/// the note duration the playhead gates), **Y = pitch**, and the box itself is
/// the note. `voice` holds its whole synth voice (waveform, filter, envelope,
/// delay, level = `voice.master`); `muted` silences it without deleting it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub center: Vec3,
    pub half: Vec3,
    /// The starting solid — the shape's base timbre family (sphere = pure,
    /// box = hollow, pyramid = bright). Kept in sync with `voice.wavetable`.
    pub primitive: Primitive,
    /// The hand-sculpted surface (⌘-drag): free displacement over the shell,
    /// whose along-length bumps add harmonics. Kept in sync with
    /// `voice.wavetable`; travels with the shape through duplicate (Copy).
    pub sculpt: SculptField,
    /// When true the shape is skipped (silent) but still drawn.
    pub muted: bool,
    /// Smooth (0) → jagged (1). Generates the shape's waveform (its silhouette)
    /// and drives how bright/harsh it sounds; kept in sync with `voice.wavetable`.
    pub roughness: f32,
    /// LFO animation phase (turns) for drawing this form, advanced by `rate·dt`
    /// each frame. Lives on the shape so it travels with it through
    /// delete/duplicate instead of desyncing from a parallel array.
    pub lfo_phase: f32,
    /// The shape's full synth voice. Its `freq_hz` is overwritten from the
    /// shape's height, and its `wavetable` from `roughness`, when built.
    pub voice: VoiceParams,
}

impl Shape {
    /// A shape at `center` with half-extents `half`, a default (smooth) voice,
    /// unmuted. Its waveform comes from its `primitive` (timbre family), its
    /// `roughness` (spectral tilt), and its depth (how many partials it stacks).
    pub fn new(primitive: Primitive, center: Vec3, half: Vec3) -> Self {
        let mut shape = Self {
            center,
            half,
            primitive,
            sculpt: SculptField::default(),
            muted: false,
            roughness: 0.0,
            lfo_phase: 0.0,
            voice: VoiceParams {
                waveform: Waveform::Wavetable,
                ..VoiceParams::default()
            },
        };
        shape.refresh_wave();
        shape
    }

    /// Number of partials this shape's depth stacks (its "wave-lines").
    pub fn partials(&self) -> usize {
        partials_for_depth(self.half.z / HALF_Z)
    }

    /// Regenerates the waveform from the current primitive + roughness +
    /// depth + sculpt. Call after any of them changes (the panel form
    /// controls, resizing the depth, or a sculpt stroke).
    pub fn refresh_wave(&mut self) {
        self.voice.wavetable = wavetable_from_form(
            self.primitive,
            self.roughness,
            self.partials(),
            &self.sculpt,
        );
        self.voice.waveform = Waveform::Wavetable;
    }

    /// Sets the roughness (spectral tilt) and regenerates the waveform.
    pub fn set_roughness(&mut self, roughness: f32) {
        self.roughness = roughness.clamp(0.0, 1.0);
        self.refresh_wave();
    }

    /// Sets the primitive (timbre family) and regenerates the waveform.
    pub fn set_primitive(&mut self, primitive: Primitive) {
        self.primitive = primitive;
        self.refresh_wave();
    }

    /// Resizes the length half-extent, scaling the voice's envelope times with
    /// it — the geometry ⇄ sound coupling: a note twice as long attacks,
    /// decays, and releases twice as slowly. (The panel's envelope sliders
    /// perform the inverse: editing them re-lengths the shape.)
    pub fn resize_length(&mut self, new_half_x: f32) {
        let old = self.half.x;
        self.half.x = new_half_x;
        self.clamp_to_stage();
        if old > 1e-5 {
            let f = self.half.x / old;
            let a = &mut self.voice.adsr;
            a.attack = (a.attack * f).clamp(0.0, config::ATTACK_MAX_S);
            a.decay = (a.decay * f).clamp(0.0, config::DECAY_MAX_S);
            a.release = (a.release * f).clamp(0.0, config::RELEASE_MAX_S);
        }
    }

    /// Sets one half-extent to `new_half` (about the fixed center), carrying
    /// that axis's sound coupling: X = length (scales the envelope), Y = pitch
    /// span (visual), Z = depth (regenerates the partial count). One truth for
    /// both resize paths — the handles and ⌥-drag.
    pub fn resize_axis(&mut self, axis: usize, new_half: f32) {
        let new_half = new_half.max(0.0);
        match axis {
            0 => self.resize_length(new_half),
            1 => {
                self.half.y = new_half;
                self.clamp_to_stage();
            }
            _ => {
                self.half.z = new_half;
                self.clamp_to_stage();
                self.refresh_wave();
            }
        }
    }

    /// Clamps the shape so it lies fully inside the stage box.
    pub fn clamp_to_stage(&mut self) {
        self.half.x = self.half.x.clamp(HALF_RANGE.0, HALF_X);
        self.half.y = self.half.y.clamp(HALF_RANGE.0, HALF_Y);
        self.half.z = self.half.z.clamp(HALF_RANGE.0, HALF_Z);
        self.center.x = self
            .center
            .x
            .clamp(-HALF_X + self.half.x, HALF_X - self.half.x);
        self.center.y = self
            .center
            .y
            .clamp(-HALF_Y + self.half.y, HALF_Y - self.half.y);
        self.center.z = self
            .center
            .z
            .clamp(-HALF_Z + self.half.z, HALF_Z - self.half.z);
    }
}

/// Every shape on the stage plus which one is selected.
#[derive(Default)]
pub struct Scene {
    pub shapes: Vec<Shape>,
    pub selected: Option<usize>,
}

impl Scene {
    /// Adds a `primitive` shape and selects it. No-op at the `MAX_SHAPES` cap.
    ///
    /// New shapes stagger across the loop (four time slots) while stepping up
    /// in pitch, so repeated adds land as a visible, audible arpeggio rather
    /// than an overlapping stack. They start centered in depth at
    /// [`DEFAULT_HALF`]'s thickness — a handful of partials; ⇧⌥-drag deeper to
    /// stack more.
    pub fn add_bar(&mut self, primitive: Primitive) {
        if self.shapes.len() >= MAX_SHAPES {
            return;
        }
        let i = self.shapes.len() as f32;
        let slot = (self.shapes.len() % 4) as f32;
        let mut shape = Shape::new(
            primitive,
            Vec3::new(-HALF_X * 0.75 + slot * HALF_X * 0.5, -0.6 + 0.2 * i, 0.0),
            DEFAULT_HALF,
        );
        shape.clamp_to_stage();
        self.push_selected(shape);
    }

    /// Places a shape for a played MIDI note (sketch mode): pitch → height, the
    /// loop `playhead` (`[0, 1)`) → its X position, a short note length — a
    /// thin, pure orb. Selects it. No-op at the `MAX_SHAPES` cap; out-of-range
    /// notes clamp to the edges.
    pub fn add_note_shape(&mut self, midi: u8, playhead: f32) {
        if self.shapes.len() >= MAX_SHAPES {
            return;
        }
        let bin = (midi.saturating_sub(config::STAGE_MIN_MIDI) as usize)
            .min(config::STAGE_PITCH_BINS - 1);
        let y = -HALF_Y + (bin as f32 + 0.5) * 2.0 * HALF_Y / config::STAGE_PITCH_BINS as f32;
        let x = -HALF_X + playhead.clamp(0.0, 1.0) * 2.0 * HALF_X;
        let mut shape = Shape::new(Primitive::Sphere, Vec3::new(x, y, 0.0), NOTE_HALF);
        shape.clamp_to_stage();
        self.push_selected(shape);
    }

    /// Duplicates the selected shape (nudged up and back in time so the copy is
    /// visible) and selects the copy. No-op with nothing selected or at the cap.
    pub fn duplicate_selected(&mut self) {
        let Some(i) = self.selected else { return };
        if self.shapes.len() >= MAX_SHAPES {
            return;
        }
        let mut copy = self.shapes[i];
        copy.center.x += DEFAULT_HALF.x;
        copy.center.y += 0.15;
        copy.clamp_to_stage();
        self.push_selected(copy);
    }

    /// Pushes `shape` and selects it. Assumes the cap was already checked.
    fn push_selected(&mut self, shape: Shape) {
        self.shapes.push(shape);
        self.selected = Some(self.shapes.len() - 1);
    }

    /// Removes the selected shape, if any.
    pub fn delete_selected(&mut self) {
        if let Some(i) = self.selected.take() {
            self.shapes.remove(i);
        }
    }

    /// Removes every shape and clears the selection.
    pub fn clear(&mut self) {
        self.shapes.clear();
        self.selected = None;
    }

    /// The selected shape, mutably.
    pub fn selected_mut(&mut self) -> Option<&mut Shape> {
        self.selected.and_then(|i| self.shapes.get_mut(i))
    }

    /// The index of the nearest shape hit by `ray`, if any.
    pub fn pick(&self, ray: &Ray) -> Option<usize> {
        self.shapes
            .iter()
            .enumerate()
            .filter_map(|(i, s)| ray.hit_box(s.center, s.half).map(|t| (i, t)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Writes the scene into `snap`: one voice slot per shape, its params from
    /// `shape.voice` (pitch overwritten from the shape's height) and its
    /// time-span from the shape's X extent. Muted shapes leave their slot
    /// absent. Only the first `STAGE_MAX_VOICES` shapes sound (== `MAX_SHAPES`).
    pub fn write_snapshot(&self, snap: &mut StageSnapshot) {
        *snap = StageSnapshot::default();
        for (slot, shape) in snap.voices.iter_mut().zip(&self.shapes) {
            if shape.muted {
                continue;
            }
            let mut params = shape.voice;
            params.freq_hz = bin_freq(pitch_bin(shape.center.y));
            let (start, end) = x_span(shape.center.x, shape.half.x);
            *slot = ShapeVoice {
                params,
                start,
                end,
                present: true,
            };
        }
    }
}

/// Maps a shape's X extent (`center ± half`) to a loop-time span in `[0, 1)`.
fn x_span(cx: f32, hx: f32) -> (f32, f32) {
    let to01 = |x: f32| ((x + HALF_X) / (2.0 * HALF_X)).clamp(0.0, 1.0);
    (to01(cx - hx), to01(cx + hx))
}

/// The pitch bin a stage height `y` falls into — its note. Shared by the
/// snapshot (→ frequency) and the display (→ swatch color).
pub fn pitch_bin(y: f32) -> usize {
    let bins = config::STAGE_PITCH_BINS;
    (((y + HALF_Y) / (2.0 * HALF_Y) * bins as f32) as usize).min(bins - 1)
}
