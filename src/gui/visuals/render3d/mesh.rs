//! Line-list geometry for the stage viewport: the wireframe stage box + floor
//! grid, the wireframe edges of placed shapes, and the playhead plane. Since
//! Phase B3 every vertex carries a full RGBA color (bars are tinted by their
//! pitch via the color map), so the whole list is rebuilt CPU-side each frame —
//! a few hundred vertices, far cheaper than a GPU round-trip would save.

use super::camera::Vec3;
use bytemuck::{Pod, Zeroable};

/// Half-extent of the stage along X (time) — the long axis.
pub const HALF_X: f32 = 1.5;
/// Half-extent along Y (pitch).
pub const HALF_Y: f32 = 1.0;
/// Half-extent along Z (timbre).
pub const HALF_Z: f32 = 1.0;
/// Grid lines per direction on the floor (between the edges).
const GRID_LINES: usize = 7;
/// Alpha of the stage box edges.
const EDGE_ALPHA: f32 = 1.0;
/// Alpha of the floor grid — dim so the frame stays the loud element.
const GRID_ALPHA: f32 = 0.25;
/// Alpha of the sweeping playhead plane.
const PLAYHEAD_ALPHA: f32 = 0.8;
/// Alpha of the selection lattice inside the selected shape — softer than the
/// contour so the outline stays crisp.
const SELECTION_MESH_ALPHA: f32 = 0.45;
/// Interior rings per axis in the selection lattice.
const SELECTION_RINGS: usize = 3;
/// Points sampled along a shape's waveform trace.
const WAVE_SAMPLES: usize = 64;
/// Depth slices the waveform is swept across — several wave-lines make the flat
/// wave read as a 3D form.
const WAVE_SLICES: usize = 5;
/// Vertices `push_wave_lines` appends: `WAVE_SLICES` polylines of `WAVE_SAMPLES`
/// points, plus one closing rib line per sample across the slices.
pub const WAVE_VERTICES: usize = WAVE_SLICES * (WAVE_SAMPLES - 1) * 2 + WAVE_SAMPLES * 2;
/// Vertices `push_playhead_lines` appends (4 lines).
pub const PLAYHEAD_VERTICES: usize = 8;
/// Vertices `push_stage_lines` appends: 12 edges + the floor grid.
pub const STAGE_VERTICES: usize = 24 + GRID_LINES * 4;
/// Vertices `push_selection_mesh` appends: per axis, `SELECTION_RINGS`
/// four-line rings.
pub const SELECTION_MESH_VERTICES: usize = 3 * SELECTION_RINGS * 8;

/// One line-list vertex: a position and a straight-alpha RGBA color.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub color: [f32; 4],
}

/// `rgb` at the given alpha.
fn rgba(rgb: [f32; 3], alpha: f32) -> [f32; 4] {
    [rgb[0], rgb[1], rgb[2], alpha]
}

/// Appends the 12 wireframe edges of the box `center ± half` to `out`, all in
/// `color`. Consecutive vertex pairs form one line each (`LineList` topology).
pub fn push_box_lines(out: &mut Vec<Vertex>, center: Vec3, half: Vec3, color: [f32; 4]) {
    // The 8 box corners, indexed by (x, y, z) sign bits.
    let corner = |x: bool, y: bool, z: bool| {
        [
            center.x + if x { half.x } else { -half.x },
            center.y + if y { half.y } else { -half.y },
            center.z + if z { half.z } else { -half.z },
        ]
    };
    // For each axis, connect the 4 corner pairs differing only there.
    for &s in &[false, true] {
        for &t in &[false, true] {
            for (a, b) in [
                (corner(false, s, t), corner(true, s, t)), // along X
                (corner(s, false, t), corner(s, true, t)), // along Y
                (corner(s, t, false), corner(s, t, true)), // along Z
            ] {
                out.push(Vertex { pos: a, color });
                out.push(Vertex { pos: b, color });
            }
        }
    }
}

/// Appends the selection lattice for the box `center ± half`: soft interior
/// rings around each axis in the shape's `rgb`, marking the selected shape
/// without dimming the others.
pub fn push_selection_mesh(out: &mut Vec<Vertex>, center: Vec3, half: Vec3, rgb: [f32; 3]) {
    let color = rgba(rgb, SELECTION_MESH_ALPHA);
    let c = [center.x, center.y, center.z];
    let h = [half.x, half.y, half.z];
    // For each axis, rectangular rings at interior fractions along it.
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for ring in 1..=SELECTION_RINGS {
            let f = ring as f32 / (SELECTION_RINGS + 1) as f32;
            let a = c[axis] - h[axis] + f * 2.0 * h[axis];
            // The ring's 4 corners in the (u, v) plane at `a`.
            let corners: Vec<[f32; 3]> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .iter()
                .map(|&(su, sv): &(f32, f32)| {
                    let mut p = [0.0; 3];
                    p[axis] = a;
                    p[u] = c[u] + su * h[u];
                    p[v] = c[v] + sv * h[v];
                    p
                })
                .collect();
            for i in 0..4 {
                for pos in [corners[i], corners[(i + 1) % 4]] {
                    out.push(Vertex { pos, color });
                }
            }
        }
    }
}

/// Appends the stage frame in `accent`: bright box edges plus a dim floor grid
/// at y = −`HALF_Y`.
pub fn push_stage_lines(out: &mut Vec<Vertex>, accent: [f32; 3]) {
    push_box_lines(
        out,
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(HALF_X, HALF_Y, HALF_Z),
        rgba(accent, EDGE_ALPHA),
    );

    let color = rgba(accent, GRID_ALPHA);
    let floor = -HALF_Y;
    for i in 1..=GRID_LINES {
        let f = i as f32 / (GRID_LINES + 1) as f32;
        let x = -HALF_X + f * 2.0 * HALF_X;
        let z = -HALF_Z + f * 2.0 * HALF_Z;
        for (a, b) in [
            ([x, floor, -HALF_Z], [x, floor, HALF_Z]),
            ([-HALF_X, floor, z], [HALF_X, floor, z]),
        ] {
            out.push(Vertex { pos: a, color });
            out.push(Vertex { pos: b, color });
        }
    }
}

/// Appends the shape's waveform as a **3D surface** in `color`: the wave
/// (`table`, one cycle in `[-1, 1]`) is drawn as `WAVE_SLICES` polylines swept
/// across the box's depth, tied together with rib lines — so the shape's form
/// *is* its sound. X spans the length, Y the amplitude (to the box height), Z
/// the depth. A smooth wave reads as a rounded ridge, a rough one as a spiky
/// crest.
pub fn push_wave_lines(
    out: &mut Vec<Vertex>,
    center: Vec3,
    half: Vec3,
    table: &[f32],
    color: [f32; 4],
) {
    if table.len() < 2 {
        return;
    }
    // Position of wave sample `i` at depth slice `s`.
    let point = |i: usize, s: usize| -> [f32; 3] {
        let f = i as f32 / (WAVE_SAMPLES - 1) as f32;
        let idx = ((f * table.len() as f32) as usize).min(table.len() - 1);
        let zf = if WAVE_SLICES > 1 {
            s as f32 / (WAVE_SLICES - 1) as f32
        } else {
            0.5
        };
        [
            center.x - half.x + f * 2.0 * half.x,
            center.y + table[idx].clamp(-1.0, 1.0) * half.y,
            center.z - half.z + zf * 2.0 * half.z,
        ]
    };
    // Each depth slice: a polyline of the wave.
    for s in 0..WAVE_SLICES {
        for i in 0..WAVE_SAMPLES - 1 {
            out.push(Vertex {
                pos: point(i, s),
                color,
            });
            out.push(Vertex {
                pos: point(i + 1, s),
                color,
            });
        }
    }
    // Ribs across the depth at each sample, tying the slices into a surface.
    for i in 0..WAVE_SAMPLES {
        out.push(Vertex {
            pos: point(i, 0),
            color,
        });
        out.push(Vertex {
            pos: point(i, WAVE_SLICES - 1),
            color,
        });
    }
}

/// Appends the playhead in `accent`: the outline of the YZ plane at loop
/// position `playhead` (`[0, 1)` mapped across the X axis).
pub fn push_playhead_lines(out: &mut Vec<Vertex>, playhead: f32, accent: [f32; 3]) {
    let color = rgba(accent, PLAYHEAD_ALPHA);
    let x = -HALF_X + playhead.clamp(0.0, 1.0) * 2.0 * HALF_X;
    let corners = [
        [x, -HALF_Y, -HALF_Z],
        [x, HALF_Y, -HALF_Z],
        [x, HALF_Y, HALF_Z],
        [x, -HALF_Y, HALF_Z],
    ];
    for i in 0..4 {
        for pos in [corners[i], corners[(i + 1) % 4]] {
            out.push(Vertex { pos, color });
        }
    }
}
