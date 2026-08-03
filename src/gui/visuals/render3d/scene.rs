//! The stage scene: the shapes placed in the box (Phase B1) and their
//! rasterization into the time × pitch sound grid (Phase B2). Pure geometry +
//! bookkeeping — rendering stays in `mod.rs`.

use super::camera::{Ray, Vec3};
use super::mesh::{HALF_X, HALF_Y, HALF_Z};
use crate::dsp::config;
use crate::dsp::stage::StageGrid;

/// Maximum number of shapes on the stage. Chosen to match the bounded voice
/// bank planned for Phase B2 (one sounding shape per voice, worst case).
pub const MAX_SHAPES: usize = 16;

/// A new bar's half-extents: long along X (time) — a sustained tone.
pub const DEFAULT_HALF: Vec3 = Vec3::new(0.4, 0.12, 0.12);

/// Half-extent limits when resizing, per axis (min keeps shapes pickable).
pub const HALF_RANGE: (f32, f32) = (0.05, 1.0);

/// One placed shape: an axis-aligned box, `center ± half`.
///
/// The position is the music (X = when, Y = pitch, Z = timbre); the extents
/// are the articulation (length = duration, height = cluster spread).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub center: Vec3,
    pub half: Vec3,
}

impl Shape {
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
    pub fn add_bar(&mut self) {
        if self.shapes.len() >= MAX_SHAPES {
            return;
        }
        let i = self.shapes.len() as f32;
        let slot = (self.shapes.len() % 4) as f32;
        let mut shape = Shape {
            center: Vec3::new(-HALF_X * 0.75 + slot * HALF_X * 0.5, -0.6 + 0.2 * i, 0.0),
            half: DEFAULT_HALF,
        };
        shape.clamp_to_stage();
        self.shapes.push(shape);
        self.selected = Some(self.shapes.len() - 1);
    }

    /// Removes the selected shape, if any.
    pub fn delete_selected(&mut self) {
        if let Some(i) = self.selected.take() {
            self.shapes.remove(i);
        }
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

    /// Rasterizes the shapes into `grid`: every cell a shape covers gets full
    /// amplitude, and the shape's depth becomes the cell's timbre (front of
    /// stage = 0 = sine, back = 1 = the drawn wavetable). Overlaps keep the
    /// later shape's timbre.
    pub fn rasterize(&self, grid: &mut StageGrid) {
        *grid = StageGrid::default();
        for s in &self.shapes {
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
            for col in c0..=c1 {
                for bin in b0..=b1 {
                    grid.amp[col][bin] = 1.0;
                    grid.timbre[col][bin] = timbre;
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
