//! The stage scene (Phase B1): the shapes placed in the box and the selection.
//! Pure geometry + bookkeeping — rendering stays in `mod.rs`, sound arrives in
//! Phase B2 when the scene is rasterized into the time × pitch grid.

use super::camera::{Ray, Vec3};
use super::mesh::{HALF_X, HALF_Y, HALF_Z};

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
    /// Adds a bar at the stage center (nudged up per existing shape so stacked
    /// adds stay visible) and selects it. No-op at the `MAX_SHAPES` cap.
    pub fn add_bar(&mut self) {
        if self.shapes.len() >= MAX_SHAPES {
            return;
        }
        let mut shape = Shape {
            center: Vec3::new(0.0, -0.2 + 0.2 * self.shapes.len() as f32, 0.0),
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
}
