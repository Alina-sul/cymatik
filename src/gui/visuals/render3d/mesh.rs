//! Line-list geometry for the stage viewport: the wireframe stage box + floor
//! grid (static, built once) and the wireframe edges of placed shapes
//! (rebuilt whenever the scene changes).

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
/// Shade (alpha multiplier) of the stage box edges.
const EDGE_SHADE: f32 = 1.0;
/// Shade of the floor grid — dim so the frame stays the loud element.
const GRID_SHADE: f32 = 0.25;
/// Shade of an unselected shape.
pub const SHAPE_SHADE: f32 = 0.55;
/// Shade of the selected shape — brightest thing on stage.
pub const SELECTED_SHADE: f32 = 1.0;
/// Shade of the sweeping playhead plane.
const PLAYHEAD_SHADE: f32 = 0.8;
/// Vertices `push_playhead_lines` appends (4 lines).
pub const PLAYHEAD_VERTICES: usize = 8;

/// One line-list vertex: a position and a shade the shader multiplies into the
/// tint's alpha (edges bright, grid dim).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub shade: f32,
}

/// Appends the 12 wireframe edges of the box `center ± half` to `out`.
/// Consecutive vertex pairs form one line each (`LineList` topology).
pub fn push_box_lines(out: &mut Vec<Vertex>, center: Vec3, half: Vec3, shade: f32) {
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
                out.push(Vertex { pos: a, shade });
                out.push(Vertex { pos: b, shade });
            }
        }
    }
}

/// Appends the playhead: the outline of the YZ plane at loop position
/// `playhead` (`[0, 1)` mapped across the X axis).
pub fn push_playhead_lines(out: &mut Vec<Vertex>, playhead: f32) {
    let x = -HALF_X + playhead.clamp(0.0, 1.0) * 2.0 * HALF_X;
    let corners = [
        [x, -HALF_Y, -HALF_Z],
        [x, HALF_Y, -HALF_Z],
        [x, HALF_Y, HALF_Z],
        [x, -HALF_Y, HALF_Z],
    ];
    for i in 0..4 {
        for pos in [corners[i], corners[(i + 1) % 4]] {
            out.push(Vertex {
                pos,
                shade: PLAYHEAD_SHADE,
            });
        }
    }
}

/// Builds the static stage line list: the box edges plus a floor grid.
pub fn stage_lines() -> Vec<Vertex> {
    let mut v = Vec::new();
    push_box_lines(
        &mut v,
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(HALF_X, HALF_Y, HALF_Z),
        EDGE_SHADE,
    );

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
