//! Line-list geometry for the stage viewport: the wireframe stage box + floor
//! grid, the displaced wireframe **shells** of placed shapes (a sphere, box,
//! or pyramid surface rippled by the shape's sound), and the playhead plane.
//! Since Phase B3 every vertex carries a full RGBA color (shapes are tinted by
//! their pitch via the color map), so the whole list is rebuilt CPU-side each
//! frame — a few tens of thousands of vertices with a full stage, still well
//! inside one frame's budget.

use super::camera::Vec3;
use crate::dsp::form::{MAX_FORM_PARTIALS, Primitive};
use crate::dsp::fx;
use bytemuck::{Pod, Zeroable};

/// Half-extent of the stage along X (time) — the long axis.
pub const HALF_X: f32 = 2.0;
/// Half-extent along Y (pitch).
pub const HALF_Y: f32 = 1.2;
/// Half-extent along Z (depth) — deep, so a shape has room to grow rich
/// (its depth sets how many partials it stacks).
pub const HALF_Z: f32 = 1.8;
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
/// Cycles the fundamental (1st harmonic) ripples across a shape's length; the
/// `k`-th harmonic ripples `k` times as many, so partials read as distinct.
const FUNDAMENTAL_CYCLES: f32 = 1.0;
/// Segments along a shell's length (u axis) — ~8 samples per cycle at
/// [`MAX_FORM_PARTIALS`], so the highest ripple order still reads.
const SHELL_U: usize = 96;
/// Segments in one cross ring around a shell.
const RING_SEGS: usize = 16;
/// Cross rings along a sphere/box shell's length.
const SHELL_RINGS: usize = 10;
/// Longitude polylines on a sphere shell.
const SPHERE_LONGS: usize = 16;
/// Longitudinal lines per long face of a box shell.
const FACE_LINES: usize = 4;
/// Base→apex lines per triangular face of a pyramid shell.
const PYR_LINES: usize = 4;
/// Segments along one base→apex pyramid line (shorter than a full length run).
const PYR_LINE_SEGS: usize = SHELL_U / 2;
/// Square cross rings up a pyramid shell (station 0 is the base perimeter).
const PYR_RINGS: usize = 8;
/// Fraction of a shape's half-extents owned by the surface ripples: the rest
/// shell sits at `1 − RIPPLE_BUDGET` inflation and the ripples move within the
/// remainder, so the displaced shell provably stays inside the AABB (which
/// keeps picking and `clamp_to_stage` honest).
const RIPPLE_BUDGET: f32 = 0.35;

/// Vertices `push_primitive_shell` appends for a sphere: longitude polylines
/// plus cross rings.
pub const SPHERE_SHELL_VERTICES: usize = SPHERE_LONGS * SHELL_U * 2 + SHELL_RINGS * RING_SEGS * 2;
/// Vertices for a box shell: longitudinal face lines, cross rings, and a
/// tic-tac-toe grid on each end cap (6 segments per cap).
pub const BOX_SHELL_VERTICES: usize =
    4 * FACE_LINES * SHELL_U * 2 + SHELL_RINGS * RING_SEGS * 2 + 2 * 6 * 2;
/// Vertices for a pyramid shell: base→apex face lines, shrinking square
/// rings, and a base tic-tac-toe grid (6 segments).
pub const PYRAMID_SHELL_VERTICES: usize =
    4 * PYR_LINES * PYR_LINE_SEGS * 2 + PYR_RINGS * RING_SEGS * 2 + 6 * 2;
/// The largest shell — sizes the per-shape slice of the vertex buffer.
pub const SHELL_VERTICES_MAX: usize = BOX_SHELL_VERTICES;
const _: () = assert!(
    SHELL_VERTICES_MAX >= SPHERE_SHELL_VERTICES && SHELL_VERTICES_MAX >= PYRAMID_SHELL_VERTICES
);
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

/// The per-frame sound state a shell renders: the filtered partial amplitudes
/// (ripple strengths), the envelope hull along the length, and the LFO's
/// pitch/amp modulation — everything `push_primitive_shell` needs to make the
/// surface move by exactly what the voice sounds like.
pub struct SurfaceMotion<'a> {
    /// Per-partial ripple amplitudes (filtered, family-weighted).
    pub amps: &'a [f32],
    /// How many partials ripple (the shape's depth).
    pub count: usize,
    /// The envelope's amplitude hull sampled along the length.
    pub hull: &'a [f32],
    /// LFO pitch modulation: stretches/compresses the ripple orders.
    pub cycle_scale: f32,
    /// LFO amp modulation (≤ 1): the whole form breathes/dips, never above rest.
    pub breath: f32,
    /// Drive amount: sharpens each ripple via the audio's waveshaper.
    pub drive: f32,
}

/// The ripple displacement profile along the shell's length, in `[-1, 1]`:
/// partial `k` contributes `k·FUNDAMENTAL_CYCLES` humps at its amplitude,
/// sharpened by the *same* `fx::drive` waveshaper the audio runs through, and
/// the whole sum is shaped by the envelope hull. Computed once per shape — it
/// depends only on the length coordinate `u`.
fn ripple_profile(motion: &SurfaceMotion<'_>) -> [f32; SHELL_U + 1] {
    let count = motion
        .count
        .clamp(1, motion.amps.len().min(MAX_FORM_PARTIALS));
    let hull_at = |u: f32| -> f32 {
        if motion.hull.len() < 2 {
            return 1.0;
        }
        motion.hull[((u * (motion.hull.len() - 1) as f32) as usize).min(motion.hull.len() - 1)]
    };
    let drive = motion.drive.clamp(0.0, 1.0);
    let mut profile = [0.0f32; SHELL_U + 1];
    for (i, d) in profile.iter_mut().enumerate() {
        let u = i as f32 / SHELL_U as f32;
        let mut v = 0.0;
        for (k, &amp) in motion.amps.iter().enumerate().take(count) {
            let harmonic = (k + 1) as f32;
            let osc =
                (std::f32::consts::TAU * harmonic * FUNDAMENTAL_CYCLES * motion.cycle_scale * u)
                    .sin();
            v += amp * fx::drive(osc, drive);
        }
        // Clamp is load-bearing: filter resonance can push amps past 1.
        *d = (v * hull_at(u)).clamp(-1.0, 1.0);
    }
    profile
}

/// Linear interpolation into the ripple profile at length coordinate `u`.
fn profile_at(profile: &[f32; SHELL_U + 1], u: f32) -> f32 {
    let x = u.clamp(0.0, 1.0) * SHELL_U as f32;
    let i = (x as usize).min(SHELL_U - 1);
    let frac = x - i as f32;
    profile[i] * (1.0 - frac) + profile[i + 1] * frac
}

/// A shell's placement: unit-space geometry `q ∈ [-1,1]³` with unit outward
/// normal `n̂` maps to world space as
/// `center + (q·(1−RIPPLE_BUDGET) + n̂·RIPPLE_BUDGET·d)·breath ⊙ half`,
/// which stays inside `center ± half` by construction (|qᵢ| ≤ 1, |n̂ᵢ| ≤ 1,
/// |d| ≤ 1, breath ≤ 1).
struct ShellFrame {
    center: Vec3,
    half: Vec3,
    breath: f32,
}

impl ShellFrame {
    /// Unit-space point `q` with unit normal `n`, displaced by `d`, in world.
    fn world(&self, q: [f32; 3], n: [f32; 3], d: f32) -> [f32; 3] {
        let place =
            |q: f32, n: f32| (q * (1.0 - RIPPLE_BUDGET) + n * RIPPLE_BUDGET * d) * self.breath;
        [
            self.center.x + place(q[0], n[0]) * self.half.x,
            self.center.y + place(q[1], n[1]) * self.half.y,
            self.center.z + place(q[2], n[2]) * self.half.z,
        ]
    }
}

/// Appends `points` as a line-list path (`closed` joins the last to the first).
fn push_path(out: &mut Vec<Vertex>, points: &[[f32; 3]], closed: bool, color: [f32; 4]) {
    let segments = if closed {
        points.len()
    } else {
        points.len() - 1
    };
    for i in 0..segments {
        for pos in [points[i], points[(i + 1) % points.len()]] {
            out.push(Vertex { pos, color });
        }
    }
}

/// Appends the shape's **shell** in `color`: its primitive's wireframe surface
/// with every vertex displaced along the outward normal by the sound's ripple
/// profile — partial `k` ripples the surface at order `k`, at its filtered
/// amplitude. More depth = more ripple orders, a closed filter smooths the
/// surface, drive sharpens it, the envelope shapes it along the length, and
/// the LFO's amp dip breathes the whole form. Always inside `center ± half`.
pub fn push_primitive_shell(
    out: &mut Vec<Vertex>,
    primitive: Primitive,
    center: Vec3,
    half: Vec3,
    motion: &SurfaceMotion<'_>,
    color: [f32; 4],
) {
    let profile = ripple_profile(motion);
    let frame = ShellFrame {
        center,
        half,
        breath: motion.breath.clamp(0.0, 1.0),
    };
    match primitive {
        Primitive::Sphere => push_sphere_shell(out, &frame, &profile, color),
        Primitive::Box => push_box_shell(out, &frame, &profile, color),
        Primitive::Pyramid => push_pyramid_shell(out, &frame, &profile, color),
    }
}

/// Sphere shell: poles on ±X (the length axis). `SPHERE_LONGS` longitude
/// polylines run pole to pole carrying the ripples; `SHELL_RINGS` cross rings
/// mark the stations. Normal = the unit-sphere point itself.
fn push_sphere_shell(
    out: &mut Vec<Vertex>,
    frame: &ShellFrame,
    profile: &[f32; SHELL_U + 1],
    color: [f32; 4],
) {
    let point = |u: f32, angle: f32| -> [f32; 3] {
        let (x, r) = (
            -(std::f32::consts::PI * u).cos(),
            (std::f32::consts::PI * u).sin(),
        );
        let q = [x, r * angle.cos(), r * angle.sin()];
        frame.world(q, q, profile_at(profile, u))
    };
    let mut line = [[0.0f32; 3]; SHELL_U + 1];
    for j in 0..SPHERE_LONGS {
        let angle = std::f32::consts::TAU * j as f32 / SPHERE_LONGS as f32;
        for (i, p) in line.iter_mut().enumerate() {
            *p = point(i as f32 / SHELL_U as f32, angle);
        }
        push_path(out, &line, false, color);
    }
    let mut ring = [[0.0f32; 3]; RING_SEGS];
    for r in 0..SHELL_RINGS {
        let u = (r + 1) as f32 / (SHELL_RINGS + 1) as f32;
        for (s, p) in ring.iter_mut().enumerate() {
            *p = point(u, std::f32::consts::TAU * s as f32 / RING_SEGS as f32);
        }
        push_path(out, &ring, true, color);
    }
}

/// Box shell: four long faces carry `FACE_LINES` interior lines each along the
/// length (normal = the face axis), square cross rings mark the stations, and
/// each end cap gets a tic-tac-toe grid.
fn push_box_shell(
    out: &mut Vec<Vertex>,
    frame: &ShellFrame,
    profile: &[f32; SHELL_U + 1],
    color: [f32; 4],
) {
    // The four long faces as (normal, in-face axis): ±Y and ±Z.
    let faces: [([f32; 3], [f32; 3]); 4] = [
        ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
    ];
    let mut line = [[0.0f32; 3]; SHELL_U + 1];
    for (n, across) in faces {
        for l in 0..FACE_LINES {
            let w = -1.0 + 2.0 * (l + 1) as f32 / (FACE_LINES + 1) as f32;
            for (i, p) in line.iter_mut().enumerate() {
                let u = i as f32 / SHELL_U as f32;
                let q = [-1.0 + 2.0 * u, n[1] + across[1] * w, n[2] + across[2] * w];
                *p = frame.world(q, n, profile_at(profile, u));
            }
            push_path(out, &line, false, color);
        }
    }
    // Cross rings: squares whose sides sit at the four faces' displaced level.
    let mut ring = [[0.0f32; 3]; RING_SEGS];
    for r in 0..SHELL_RINGS {
        let u = (r + 1) as f32 / (SHELL_RINGS + 1) as f32;
        let d = profile_at(profile, u);
        let x = -1.0 + 2.0 * u;
        for (s, p) in ring.iter_mut().enumerate() {
            let (yz, n) = square_perimeter(s as f32 / RING_SEGS as f32);
            *p = frame.world([x, yz[0], yz[1]], [0.0, n[0], n[1]], d);
        }
        push_path(out, &ring, true, color);
    }
    // End caps at u = 0 and 1: a 3-line grid each way (6 segments per cap),
    // displaced along ±X.
    for (u, nx) in [(0.0, -1.0), (1.0, 1.0)] {
        let d = profile_at(profile, u);
        let n = [nx, 0.0, 0.0];
        for w in [-0.5f32, 0.0, 0.5] {
            for (a, b) in [([nx, w, -1.0], [nx, w, 1.0]), ([nx, -1.0, w], [nx, 1.0, w])] {
                push_path(
                    out,
                    &[frame.world(a, n, d), frame.world(b, n, d)],
                    false,
                    color,
                );
            }
        }
    }
}

/// A point on the unit square's perimeter at fraction `t ∈ [0,1)`, plus the
/// outward side normal it lies on (corners take the side just entered).
fn square_perimeter(t: f32) -> ([f32; 2], [f32; 2]) {
    let s = t * 4.0;
    let (side, f) = ((s as usize).min(3), s - (s as usize).min(3) as f32);
    match side {
        0 => ([-1.0 + 2.0 * f, 1.0], [0.0, 1.0]),
        1 => ([1.0, 1.0 - 2.0 * f], [1.0, 0.0]),
        2 => ([1.0 - 2.0 * f, -1.0], [0.0, -1.0]),
        _ => ([-1.0, -1.0 + 2.0 * f], [-1.0, 0.0]),
    }
}

/// Pyramid shell: a square base spanning the AABB floor with the apex at the
/// top center. Base→apex lines carry the ripples (each vertex samples the
/// profile at its own length coordinate), square rings shrink toward the apex
/// (station 0 = the base perimeter), and the base gets a tic-tac-toe grid.
fn push_pyramid_shell(
    out: &mut Vec<Vertex>,
    frame: &ShellFrame,
    profile: &[f32; SHELL_U + 1],
    color: [f32; 4],
) {
    let apex = [0.0f32, 1.0, 0.0];
    // Side-face outward normals (unit): the ±Z and ±X faces of the pyramid.
    let inv = 1.0 / 5.0f32.sqrt();
    let face_n = |dx: f32, dz: f32| [2.0 * dx * inv, inv, 2.0 * dz * inv];
    // Base edges as (corner, along, face normal) — the edge each face rises from.
    let faces: [([f32; 3], [f32; 3], [f32; 3]); 4] = [
        ([-1.0, -1.0, 1.0], [2.0, 0.0, 0.0], face_n(0.0, 1.0)),
        ([1.0, -1.0, -1.0], [-2.0, 0.0, 0.0], face_n(0.0, -1.0)),
        ([1.0, -1.0, 1.0], [0.0, 0.0, -2.0], face_n(1.0, 0.0)),
        ([-1.0, -1.0, -1.0], [0.0, 0.0, 2.0], face_n(-1.0, 0.0)),
    ];
    let mut line = [[0.0f32; 3]; PYR_LINE_SEGS + 1];
    for (corner, along, n) in faces {
        for l in 0..PYR_LINES {
            let f = (l + 1) as f32 / (PYR_LINES + 1) as f32;
            let base = [
                corner[0] + along[0] * f,
                corner[1],
                corner[2] + along[2] * f,
            ];
            for (i, p) in line.iter_mut().enumerate() {
                let t = i as f32 / PYR_LINE_SEGS as f32;
                let q = [
                    base[0] * (1.0 - t) + apex[0] * t,
                    base[1] * (1.0 - t) + apex[1] * t,
                    base[2] * (1.0 - t) + apex[2] * t,
                ];
                *p = frame.world(q, n, profile_at(profile, (q[0] + 1.0) * 0.5));
            }
            push_path(out, &line, false, color);
        }
    }
    // Shrinking square rings up the height; ring 0 is the base perimeter.
    let mut ring = [[0.0f32; 3]; RING_SEGS];
    for r in 0..PYR_RINGS {
        let y = -1.0 + 2.0 * r as f32 / PYR_RINGS as f32;
        let size = (1.0 - y) * 0.5; // 1 at the base, 0 at the apex
        for (s, p) in ring.iter_mut().enumerate() {
            let (yz, sn) = square_perimeter(s as f32 / RING_SEGS as f32);
            let q = [yz[0] * size, y, yz[1] * size];
            let n = face_n(sn[0], sn[1]);
            *p = frame.world(q, n, profile_at(profile, (q[0] + 1.0) * 0.5));
        }
        push_path(out, &ring, true, color);
    }
    // Base grid: 3 lines each way (6 segments), displaced downward. Each
    // endpoint samples the profile at its own length coordinate.
    let n = [0.0, -1.0, 0.0];
    for w in [-0.5f32, 0.0, 0.5] {
        for (a, b) in [
            ([w, -1.0, -1.0], [w, -1.0, 1.0]), // along Z at fixed length
            ([-1.0, -1.0, w], [1.0, -1.0, w]), // along the length
        ] {
            push_path(
                out,
                &[
                    frame.world(a, n, profile_at(profile, (a[0] + 1.0) * 0.5)),
                    frame.world(b, n, profile_at(profile, (b[0] + 1.0) * 0.5)),
                ],
                false,
                color,
            );
        }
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
