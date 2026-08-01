//! The stage geometry: line-list vertices for the wireframe box and its floor
//! grid. Built once on the CPU at init; the GPU never sees geometry changes in
//! Phase B0.

use bytemuck::{Pod, Zeroable};

/// Half-extent of the stage along X (time) — the long axis.
pub const HALF_X: f32 = 1.5;
/// Half-extent along Y (pitch).
pub const HALF_Y: f32 = 1.0;
/// Half-extent along Z (timbre).
pub const HALF_Z: f32 = 1.0;
/// Grid lines per direction on the floor (between the edges).
const GRID_LINES: usize = 7;
/// Shade (alpha multiplier) of the box edges.
const EDGE_SHADE: f32 = 1.0;
/// Shade of the floor grid — dim so the frame stays the loud element.
const GRID_SHADE: f32 = 0.25;

/// One line-list vertex: a position and a shade the shader multiplies into the
/// tint's alpha (edges bright, grid dim).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub shade: f32,
}

/// Builds the stage's line list: the 12 box edges plus a floor grid.
/// Consecutive pairs form one line each (`wgpu` `LineList` topology).
pub fn stage_lines() -> Vec<Vertex> {
    let mut v = Vec::new();

    // The 8 box corners, indexed by (x, y, z) sign bits.
    let corner = |x: bool, y: bool, z: bool| {
        [
            if x { HALF_X } else { -HALF_X },
            if y { HALF_Y } else { -HALF_Y },
            if z { HALF_Z } else { -HALF_Z },
        ]
    };

    // 12 edges: for each axis, connect the 4 corner pairs differing only there.
    let mut edge = |a: [f32; 3], b: [f32; 3]| {
        v.push(Vertex {
            pos: a,
            shade: EDGE_SHADE,
        });
        v.push(Vertex {
            pos: b,
            shade: EDGE_SHADE,
        });
    };
    for &s in &[false, true] {
        for &t in &[false, true] {
            edge(corner(false, s, t), corner(true, s, t)); // along X
            edge(corner(s, false, t), corner(s, true, t)); // along Y
            edge(corner(s, t, false), corner(s, t, true)); // along Z
        }
    }

    // Floor grid at y = -HALF_Y: interior lines along X and along Z.
    let floor = -HALF_Y;
    for i in 1..=GRID_LINES {
        let f = i as f32 / (GRID_LINES + 1) as f32;
        let x = -HALF_X + f * 2.0 * HALF_X;
        let z = -HALF_Z + f * 2.0 * HALF_Z;
        for (a, b) in [
            ([x, floor, -HALF_Z], [x, floor, HALF_Z]),
            ([-HALF_X, floor, z], [HALF_X, floor, z]),
        ] {
            v.push(Vertex {
                pos: a,
                shade: GRID_SHADE,
            });
            v.push(Vertex {
                pos: b,
                shade: GRID_SHADE,
            });
        }
    }

    v
}
