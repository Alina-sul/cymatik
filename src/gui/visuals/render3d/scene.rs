//! The stage scene: the shapes placed in the box (Phase B1) and their
//! rasterization into the time × pitch sound grid (Phase B2). Pure geometry +
//! bookkeeping — rendering stays in `mod.rs`.

use super::camera::{Ray, Vec3};
use super::mesh::{HALF_X, HALF_Y, HALF_Z};
use crate::dsp::config;
use crate::dsp::osc::Waveform;
use crate::dsp::stage::StageGrid;

/// Maximum number of shapes on the stage. Chosen to match the bounded voice
/// bank planned for Phase B2 (one sounding shape per voice, worst case).
pub const MAX_SHAPES: usize = 16;

/// A new bar's half-extents: long along X (time) — a sustained tone.
pub const DEFAULT_HALF: Vec3 = Vec3::new(0.4, 0.12, 0.12);

/// Half-extent limits when resizing, per axis. The min is a hair under one
/// pitch bin so a played note can occupy a single semitone.
pub const HALF_RANGE: (f32, f32) = (0.02, 1.0);

/// Half-height of one pitch bin in stage space (a single semitone).
const BIN_HALF_Y: f32 = HALF_Y / config::STAGE_PITCH_BINS as f32;

/// Half-extents of a note-placed bar (Phase D): one semitone tall (pitch-exact)
/// but a long, deep streak so it reads clearly as a bar on the stage.
const NOTE_HALF: Vec3 = Vec3::new(0.22, BIN_HALF_Y * 0.98, 0.45);

/// One placed shape: an axis-aligned box, `center ± half`.
///
/// The position is the music (X = when, Y = pitch, Z = how far the timbre
/// morphs toward `waveform`); the extents are the articulation (length =
/// duration, height = cluster spread); `level` is its volume and `muted`
/// silences it without deleting it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub center: Vec3,
    pub half: Vec3,
    /// Output level of this shape's cells (0–1).
    pub level: f32,
    /// When true the shape is skipped in `rasterize` (silent) but still drawn.
    pub muted: bool,
    /// The "character" waveform its depth (Z) morphs the tone toward.
    pub waveform: Waveform,
}

impl Shape {
    /// A shape at `center` with half-extents `half`, full level, unmuted, its
    /// timbre morphing toward the drawn wavetable (the pre-Phase-D default).
    pub fn new(center: Vec3, half: Vec3) -> Self {
        Self {
            center,
            half,
            level: 1.0,
            muted: false,
            waveform: Waveform::Wavetable,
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
    /// Adds a bar and selects it. No-op at the `MAX_SHAPES` cap.
    ///
    /// New bars stagger across the loop (four time slots) while stepping up in
    /// pitch, so repeated adds land as a visible, audible arpeggio rather than
    /// an overlapping stack (bars at one spot merge visually into a column).
    pub fn add_bar(&mut self, waveform: Waveform) {
        if self.shapes.len() >= MAX_SHAPES {
            return;
        }
        let i = self.shapes.len() as f32;
        let slot = (self.shapes.len() % 4) as f32;
        let mut shape = Shape::new(
            Vec3::new(-HALF_X * 0.75 + slot * HALF_X * 0.5, -0.6 + 0.2 * i, 0.0),
            DEFAULT_HALF,
        );
        shape.waveform = waveform;
        shape.clamp_to_stage();
        self.push_selected(shape);
    }

    /// Places a bar for a played MIDI note (Phase D): pitch → height, the loop
    /// `playhead` (`[0, 1)`) → its X position, one semitone tall, carrying the
    /// current `waveform` and pushed to the back so that tone is fully heard.
    /// Selects it. No-op at the `MAX_SHAPES` cap; out-of-range notes clamp to
    /// the stage's edge bins.
    pub fn add_note_bar(&mut self, midi: u8, playhead: f32, waveform: Waveform) {
        if self.shapes.len() >= MAX_SHAPES {
            return;
        }
        let bin = (midi.saturating_sub(config::STAGE_MIN_MIDI) as usize)
            .min(config::STAGE_PITCH_BINS - 1);
        let x = -HALF_X + playhead.clamp(0.0, 1.0) * 2.0 * HALF_X;
        let z = HALF_Z - NOTE_HALF.z; // back of stage → the waveform fully voiced
        let mut shape = Shape::new(Vec3::new(x, bin_center_y(bin), z), NOTE_HALF);
        shape.waveform = waveform;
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

    /// Rasterizes the shapes into `grid`: every cell a shape covers gets that
    /// shape's level, and its depth becomes the cell's timbre (front of stage
    /// = 0 = sine, back = 1 = the drawn wavetable). Muted shapes are skipped;
    /// overlaps keep the later shape's level and timbre.
    pub fn rasterize(&self, grid: &mut StageGrid) {
        *grid = StageGrid::default();
        for s in &self.shapes {
            if s.muted || s.level <= 0.0 {
                continue;
            }
            let (c0, c1) = span(
                s.center.x - s.half.x,
                s.center.x + s.half.x,
                HALF_X,
                config::STAGE_TIME_STEPS,
            );
            let (b0, b1) = span(
                s.center.y - s.half.y,
                s.center.y + s.half.y,
                HALF_Y,
                config::STAGE_PITCH_BINS,
            );
            let timbre = (s.center.z + HALF_Z) / (2.0 * HALF_Z);
            let waveform = s.waveform.to_index();
            for col in c0..=c1 {
                for bin in b0..=b1 {
                    grid.amp[col][bin] = s.level;
                    grid.timbre[col][bin] = timbre;
                    grid.waveform[col][bin] = waveform;
                }
            }
        }
    }
}

/// Maps the stage-space interval `[lo, hi]` (an axis with half-extent `half`)
/// to the inclusive index range it covers in a grid of `steps` cells.
fn span(lo: f32, hi: f32, half: f32, steps: usize) -> (usize, usize) {
    let cell = |v: f32| ((v + half) / (2.0 * half) * steps as f32) as usize;
    // Nudge off the exact upper edge so `hi` at the boundary stays in-range.
    (cell(lo).min(steps - 1), cell(hi - 1e-6).min(steps - 1))
}

/// The pitch bin a stage height `y` falls into (what a shape centered there
/// sounds as) — the display-side twin of the `rasterize` row mapping.
pub fn pitch_bin(y: f32) -> usize {
    let bins = config::STAGE_PITCH_BINS;
    (((y + HALF_Y) / (2.0 * HALF_Y) * bins as f32) as usize).min(bins - 1)
}

/// The stage-space Y at the center of pitch bin `bin` (inverse of `pitch_bin`).
fn bin_center_y(bin: usize) -> f32 {
    -HALF_Y + (bin as f32 + 0.5) * 2.0 * BIN_HALF_Y
}
