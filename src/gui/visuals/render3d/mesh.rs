//! Line-list geometry for the stage viewport: the wireframe stage box + floor
//! grid, the displaced wireframe **shells** of placed shapes (a sphere, box,
//! or pyramid surface rippled by the shape's sound), and the playhead plane.
//! Since Phase B3 every vertex carries a full RGBA color (shapes are tinted by
//! their pitch via the color map), so the whole list is rebuilt CPU-side each
//! frame — a few tens of thousands of vertices with a full stage, still well
//! inside one frame's budget.

use super::camera::Vec3;
use crate::dsp::form::{MAX_FORM_PARTIALS, Primitive, SculptField};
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
/// How a shape's half-extents are budgeted between the rest shell and its two
/// displacements. The rest surface sits at `BASE_SHARE` inflation; the hand
/// sculpt owns `SCULPT_SHARE` and the sound ripples `RIPPLE_SHARE` of the
/// remaining room, so the fully-displaced shell provably stays inside the
/// AABB (which keeps picking and `clamp_to_stage` honest).
const BASE_SHARE: f32 = 0.50;
/// The sculpt's share of the half-extents (⌘-drag displacement, ±1 field).
const SCULPT_SHARE: f32 = 0.30;
/// The sound ripples' share of the half-extents.
const RIPPLE_SHARE: f32 = 0.20;
const _: () = assert!(BASE_SHARE + SCULPT_SHARE + RIPPLE_SHARE <= 1.0);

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
    /// The shape's hand-sculpted surface (⌘-drag), drawn literally.
    pub sculpt: &'a SculptField,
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
/// `center + (q·BASE + n̂·(SCULPT·s(u,t) + RIPPLE·d(u)))·breath ⊙ half`,
/// which stays inside `center ± half` by construction (|qᵢ| ≤ 1, |n̂ᵢ| ≤ 1,
/// |s| ≤ 1, |d| ≤ 1, breath ≤ 1, shares sum ≤ 1). The sculpt and ripples
/// superpose within their own shares — never sum-then-clamp, that would break
/// the proof.
struct ShellFrame<'a> {
    center: Vec3,
    half: Vec3,
    breath: f32,
    /// The sound-ripple displacement along the length.
    profile: &'a [f32; SHELL_U + 1],
    /// The hand-sculpted displacement over the (u, t) chart.
    sculpt: &'a SculptField,
}

impl ShellFrame<'_> {
    /// Places unit-space `q`/`n` with explicit sculpt `s` + ripple `d`.
    fn place(&self, q: [f32; 3], n: [f32; 3], s: f32, d: f32) -> [f32; 3] {
        let f = |q: f32, n: f32| {
            (q * BASE_SHARE + n * (SCULPT_SHARE * s + RIPPLE_SHARE * d)) * self.breath
        };
        [
            self.center.x + f(q[0], n[0]) * self.half.x,
            self.center.y + f(q[1], n[1]) * self.half.y,
            self.center.z + f(q[2], n[2]) * self.half.z,
        ]
    }

    /// A lateral-surface point at chart position (`u`, `t`), in world.
    fn world(&self, q: [f32; 3], n: [f32; 3], u: f32, t: f32) -> [f32; 3] {
        self.place(q, n, self.sculpt.sample(u, t), profile_at(self.profile, u))
    }

    /// A cap/base point at length `u` — the chart is degenerate there, so it
    /// carries ripples but no sculpt.
    fn world_cap(&self, q: [f32; 3], n: [f32; 3], u: f32) -> [f32; 3] {
        self.place(q, n, 0.0, profile_at(self.profile, u))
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
/// with every vertex displaced along the outward normal by the hand **sculpt**
/// (⌘-drag) plus the sound's ripple profile — partial `k` ripples the surface
/// at order `k`, at its filtered amplitude. More depth = more ripple orders, a
/// closed filter smooths the surface, drive sharpens it, the envelope shapes
/// it along the length, and the LFO's amp dip breathes the whole form. Always
/// inside `center ± half`.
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
        profile: &profile,
        sculpt: motion.sculpt,
    };
    match primitive {
        Primitive::Sphere => push_sphere_shell(out, &frame, color),
        Primitive::Box => push_box_shell(out, &frame, color),
        Primitive::Pyramid => push_pyramid_shell(out, &frame, color),
    }
}

/// Sphere shell: poles on ±X (the length axis). `SPHERE_LONGS` longitude
/// polylines run pole to pole carrying the displacements; `SHELL_RINGS` cross
/// rings mark the stations. Normal = the unit-sphere point itself; chart
/// `t` = the angle around the length axis, in turns.
fn push_sphere_shell(out: &mut Vec<Vertex>, frame: &ShellFrame<'_>, color: [f32; 4]) {
    let point = |u: f32, t: f32| -> [f32; 3] {
        let angle = std::f32::consts::TAU * t;
        let (x, r) = (
            -(std::f32::consts::PI * u).cos(),
            (std::f32::consts::PI * u).sin(),
        );
        let q = [x, r * angle.cos(), r * angle.sin()];
        frame.world(q, q, u, t)
    };
    let mut line = [[0.0f32; 3]; SHELL_U + 1];
    for j in 0..SPHERE_LONGS {
        let t = j as f32 / SPHERE_LONGS as f32;
        for (i, p) in line.iter_mut().enumerate() {
            *p = point(i as f32 / SHELL_U as f32, t);
        }
        push_path(out, &line, false, color);
    }
    let mut ring = [[0.0f32; 3]; RING_SEGS];
    for r in 0..SHELL_RINGS {
        let u = (r + 1) as f32 / (SHELL_RINGS + 1) as f32;
        for (s, p) in ring.iter_mut().enumerate() {
            *p = point(u, s as f32 / RING_SEGS as f32);
        }
        push_path(out, &ring, true, color);
    }
}

/// Box shell: four long faces carry `FACE_LINES` interior lines each along the
/// length (normal = the face axis), square cross rings mark the stations, and
/// each end cap gets a tic-tac-toe grid (ripples only — the sculpt chart is
/// lateral). Chart `t` = the cross-section perimeter fraction.
fn push_box_shell(out: &mut Vec<Vertex>, frame: &ShellFrame<'_>, color: [f32; 4]) {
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
            // The line's fixed cross-section position and its chart t.
            let (cy, cz) = (n[1] + across[1] * w, n[2] + across[2] * w);
            let t = square_perimeter_inv(cy, cz);
            for (i, p) in line.iter_mut().enumerate() {
                let u = i as f32 / SHELL_U as f32;
                *p = frame.world([-1.0 + 2.0 * u, cy, cz], n, u, t);
            }
            push_path(out, &line, false, color);
        }
    }
    // Cross rings: squares whose sides sit at the four faces' displaced level.
    let mut ring = [[0.0f32; 3]; RING_SEGS];
    for r in 0..SHELL_RINGS {
        let u = (r + 1) as f32 / (SHELL_RINGS + 1) as f32;
        let x = -1.0 + 2.0 * u;
        for (s, p) in ring.iter_mut().enumerate() {
            let t = s as f32 / RING_SEGS as f32;
            let (yz, n) = square_perimeter(t);
            *p = frame.world([x, yz[0], yz[1]], [0.0, n[0], n[1]], u, t);
        }
        push_path(out, &ring, true, color);
    }
    // End caps at u = 0 and 1: a 3-line grid each way (6 segments per cap),
    // displaced along ±X.
    for (u, nx) in [(0.0, -1.0), (1.0, 1.0)] {
        let n = [nx, 0.0, 0.0];
        for w in [-0.5f32, 0.0, 0.5] {
            for (a, b) in [([nx, w, -1.0], [nx, w, 1.0]), ([nx, -1.0, w], [nx, 1.0, w])] {
                push_path(
                    out,
                    &[frame.world_cap(a, n, u), frame.world_cap(b, n, u)],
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

/// The inverse of [`square_perimeter`]: the perimeter fraction `t ∈ [0,1)` of
/// a point on (or near) the unit square's boundary. Side chosen by the larger
/// coordinate; corners resolve to either adjacent side (both are correct).
fn square_perimeter_inv(a: f32, b: f32) -> f32 {
    if b >= a.abs() {
        (a + 1.0) / 2.0 / 4.0 // side 0: b = +1
    } else if a >= b.abs() {
        (1.0 + (1.0 - b) / 2.0) / 4.0 // side 1: a = +1
    } else if -b >= a.abs() {
        (2.0 + (1.0 - a) / 2.0) / 4.0 // side 2: b = −1
    } else {
        (3.0 + (b + 1.0) / 2.0) / 4.0 // side 3: a = −1
    }
}

/// The outward unit normal of a pyramid side face, from the face's horizontal
/// outward direction (`dx`, `dz` — one of them ±1). Faces rise base→apex, so
/// every side normal also tilts up.
fn pyramid_face_normal(dx: f32, dz: f32) -> [f32; 3] {
    let inv = 1.0 / 5.0f32.sqrt();
    [2.0 * dx * inv, inv, 2.0 * dz * inv]
}

/// Pyramid shell: a square base spanning the AABB floor with the apex at the
/// top center. Base→apex lines carry the displacements (each vertex samples
/// the chart at its own length coordinate; `t` is constant per line — the
/// (x,z) direction from the apex doesn't change on the way up), square rings
/// shrink toward the apex (station 0 = the base perimeter), and the base gets
/// a tic-tac-toe grid (ripples only).
fn push_pyramid_shell(out: &mut Vec<Vertex>, frame: &ShellFrame<'_>, color: [f32; 4]) {
    let apex = [0.0f32, 1.0, 0.0];
    // Base edges as (corner, along, face normal) — the edge each face rises from.
    let faces: [([f32; 3], [f32; 3], [f32; 3]); 4] = [
        (
            [-1.0, -1.0, 1.0],
            [2.0, 0.0, 0.0],
            pyramid_face_normal(0.0, 1.0),
        ),
        (
            [1.0, -1.0, -1.0],
            [-2.0, 0.0, 0.0],
            pyramid_face_normal(0.0, -1.0),
        ),
        (
            [1.0, -1.0, 1.0],
            [0.0, 0.0, -2.0],
            pyramid_face_normal(1.0, 0.0),
        ),
        (
            [-1.0, -1.0, -1.0],
            [0.0, 0.0, 2.0],
            pyramid_face_normal(-1.0, 0.0),
        ),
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
            let t = square_perimeter_inv(base[0], base[2]);
            for (i, p) in line.iter_mut().enumerate() {
                let rise = i as f32 / PYR_LINE_SEGS as f32;
                let q = [
                    base[0] * (1.0 - rise) + apex[0] * rise,
                    base[1] * (1.0 - rise) + apex[1] * rise,
                    base[2] * (1.0 - rise) + apex[2] * rise,
                ];
                *p = frame.world(q, n, (q[0] + 1.0) * 0.5, t);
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
            let t = s as f32 / RING_SEGS as f32;
            let (xz, sn) = square_perimeter(t);
            let q = [xz[0] * size, y, xz[1] * size];
            let n = pyramid_face_normal(sn[0], sn[1]);
            *p = frame.world(q, n, (q[0] + 1.0) * 0.5, t);
        }
        push_path(out, &ring, true, color);
    }
    // Base grid: 3 lines each way (6 segments), displaced downward (ripples
    // only). Each endpoint samples the profile at its own length coordinate.
    let n = [0.0, -1.0, 0.0];
    for w in [-0.5f32, 0.0, 0.5] {
        for (a, b) in [
            ([w, -1.0, -1.0], [w, -1.0, 1.0]), // along Z at fixed length
            ([-1.0, -1.0, w], [1.0, -1.0, w]), // along the length
        ] {
            push_path(
                out,
                &[
                    frame.world_cap(a, n, (a[0] + 1.0) * 0.5),
                    frame.world_cap(b, n, (b[0] + 1.0) * 0.5),
                ],
                false,
                color,
            );
        }
    }
}

/// Where a pick landed on a shape's **rest surface**: the sculpt-chart
/// coordinates to brush at, plus the world-space point and outward normal
/// (the direction increasing sculpt moves the surface).
pub struct SurfaceAnchor {
    pub u: f32,
    pub t: f32,
    pub point: Vec3,
    pub normal: Vec3,
}

/// Chart-search resolution for [`nearest_surface_anchor`].
const ANCHOR_STEPS_U: usize = 48;
const ANCHOR_STEPS_T: usize = 32;

/// The rest-surface point (s = d = 0, breath = 1, `BASE_SHARE` inflation)
/// nearest to `p`, over the primitive's lateral chart. Coarse grid search —
/// ~1.5k distance checks, run once per sculpt-drag start.
pub fn nearest_surface_anchor(
    primitive: Primitive,
    center: Vec3,
    half: Vec3,
    p: Vec3,
) -> SurfaceAnchor {
    let mut best_d2 = f32::INFINITY;
    let mut best = SurfaceAnchor {
        u: 0.5,
        t: 0.0,
        point: center,
        normal: Vec3::new(0.0, 1.0, 0.0),
    };
    for iu in 0..=ANCHOR_STEPS_U {
        let a = iu as f32 / ANCHOR_STEPS_U as f32;
        for it in 0..ANCHOR_STEPS_T {
            let b = it as f32 / ANCHOR_STEPS_T as f32;
            let (q, n, u, t) = chart_point(primitive, a, b);
            let point = Vec3::new(
                center.x + q[0] * BASE_SHARE * half.x,
                center.y + q[1] * BASE_SHARE * half.y,
                center.z + q[2] * BASE_SHARE * half.z,
            );
            let diff = point - p;
            let d2 = diff.dot(diff);
            if d2 < best_d2 {
                best_d2 = d2;
                best = SurfaceAnchor {
                    u,
                    t,
                    point,
                    // The world direction the sculpt displaces along.
                    normal: Vec3::new(n[0] * half.x, n[1] * half.y, n[2] * half.z).normalized(),
                };
            }
        }
    }
    best
}

/// A lateral-surface sample for the anchor search: unit-space point + normal
/// and the sculpt-chart (u, t) it brushes. `a` runs along the primitive's
/// natural sweep (sphere/box: the length; pyramid: the height), `b` around
/// the cross-section.
fn chart_point(primitive: Primitive, a: f32, b: f32) -> ([f32; 3], [f32; 3], f32, f32) {
    match primitive {
        Primitive::Sphere => {
            let angle = std::f32::consts::TAU * b;
            let (x, r) = (
                -(std::f32::consts::PI * a).cos(),
                (std::f32::consts::PI * a).sin(),
            );
            let q = [x, r * angle.cos(), r * angle.sin()];
            (q, q, a, b)
        }
        Primitive::Box => {
            let (yz, n) = square_perimeter(b);
            ([-1.0 + 2.0 * a, yz[0], yz[1]], [0.0, n[0], n[1]], a, b)
        }
        Primitive::Pyramid => {
            let y = -1.0 + 2.0 * a;
            let size = (1.0 - y) * 0.5;
            let (xz, sn) = square_perimeter(b);
            let q = [xz[0] * size, y, xz[1] * size];
            (q, pyramid_face_normal(sn[0], sn[1]), (q[0] + 1.0) * 0.5, b)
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
