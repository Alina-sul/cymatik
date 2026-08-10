//! Geometry for the stage viewport, rebuilt CPU-side each frame (every vertex
//! carries a full RGBA color — shapes are tinted by their pitch via the color
//! map). Two lists feed two pipelines:
//!
//! - **Lines** (`Vertex`): the wireframe stage box + floor grid, each shape's
//!   displaced wire **shell** (drawn faintly over its solid as ripple detail,
//!   or alone when muted), and the playhead plane.
//! - **Solids** (`SolidVertex`, since Phase H): each shape's lit **solid
//!   shell** — the same displaced surface as a triangle grid with per-vertex
//!   normals (derived from grid neighbors) — plus the resize handles. The
//!   solid sits at [`SOLID_INSET`] of the displacement so the wires ride just
//!   above it without z-fighting.
//!
//! ~150k solid vertices with a full 16-shape stage — still well inside one
//! frame's budget on the GUI thread.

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
/// The solid surface sits at this fraction of the wire shell's offset from the
/// shape's center, so the wire detail rides just above the solid instead of
/// z-fighting it (a geometric inset — depth bias is polygon-only on Metal).
const SOLID_INSET: f32 = 0.99;
/// Quads along a solid shell's length.
const SOLID_U: usize = 48;
/// Quads around a solid shell's cross-section (multiple of 4, so box and
/// pyramid corners are sampled exactly).
const SOLID_T: usize = 32;
const _: () = assert!(SOLID_T.is_multiple_of(4));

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

/// Solid vertices `push_primitive_solid` appends for a sphere: the lateral
/// quad grid, two triangles (6 vertices) per quad.
pub const SPHERE_SOLID_VERTICES: usize = SOLID_U * SOLID_T * 6;
/// For a box: the lateral grid plus one flat quad per end cap (the caps are
/// displaced rigidly by the profile, so they stay planar).
pub const BOX_SOLID_VERTICES: usize = SOLID_U * SOLID_T * 6 + 2 * 6;
/// For a pyramid: the lateral grid plus the base strip (the base is *not*
/// planar — each station samples the ripple profile at its own length).
pub const PYRAMID_SOLID_VERTICES: usize = SOLID_U * SOLID_T * 6 + SOLID_U * 6;
/// The largest solid — sizes the per-shape slice of the solid vertex buffer.
pub const SOLID_VERTICES_MAX: usize = PYRAMID_SOLID_VERTICES;
const _: () = assert!(
    SOLID_VERTICES_MAX >= SPHERE_SOLID_VERTICES && SOLID_VERTICES_MAX >= BOX_SOLID_VERTICES
);
/// Solid vertices per resize handle (an octahedron: 8 triangles).
pub const HANDLE_VERTICES: usize = 24;

/// One line-list vertex: a position and a straight-alpha RGBA color.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub color: [f32; 4],
}

/// One solid (triangle-list) vertex: position, outward normal for the lambert
/// shading, and a straight-alpha RGBA color.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SolidVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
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

/// Per-partial ripple bases along the shell's length: partial `k`'s row is
/// `amp_k · drive(sin(k·…·u)) · hull(u)` — its `k·FUNDAMENTAL_CYCLES` humps at
/// its amplitude, sharpened by the *same* `fx::drive` waveshaper the audio
/// runs through, shaped by the envelope hull. Computed once per shape;
/// [`ShellFrame::ripple_at`] then spins each row into `cos(k·θ)` lobes around
/// the cross-section. Rows past `count` stay zero.
fn ripple_bases(motion: &SurfaceMotion<'_>) -> [[f32; SHELL_U + 1]; MAX_FORM_PARTIALS] {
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
    let mut bases = [[0.0f32; SHELL_U + 1]; MAX_FORM_PARTIALS];
    for (k, row) in bases.iter_mut().enumerate().take(count) {
        let amp = motion.amps[k];
        let harmonic = (k + 1) as f32;
        for (i, b) in row.iter_mut().enumerate() {
            let u = i as f32 / SHELL_U as f32;
            let osc =
                (std::f32::consts::TAU * harmonic * FUNDAMENTAL_CYCLES * motion.cycle_scale * u)
                    .sin();
            *b = amp * fx::drive(osc, drive) * hull_at(u);
        }
    }
    bases
}

/// A shell's placement: unit-space geometry `q ∈ [-1,1]³` with unit outward
/// normal `n̂` maps to world space as
/// `center + (q·BASE + n̂·(SCULPT·s(u,t) + RIPPLE·d(u,t)))·breath ⊙ half`,
/// which stays inside `center ± half` by construction (|qᵢ| ≤ 1, |n̂ᵢ| ≤ 1,
/// |s| ≤ 1, |d| ≤ 1, breath ≤ 1, shares sum ≤ 1). The sculpt and ripples
/// superpose within their own shares — never sum-then-clamp, that would break
/// the proof.
struct ShellFrame<'a> {
    center: Vec3,
    half: Vec3,
    breath: f32,
    /// Extra offset scale: 1 for the wire shell, [`SOLID_INSET`] for the solid
    /// underneath it (an inset only shrinks, so containment still holds).
    inset: f32,
    /// Per-partial ripple bases along the length ([`ripple_bases`]).
    bases: &'a [[f32; SHELL_U + 1]; MAX_FORM_PARTIALS],
    /// How many base rows carry partials (the rest are zero).
    count: usize,
    /// The hand-sculpted displacement over the (u, t) chart.
    sculpt: &'a SculptField,
}

impl ShellFrame<'_> {
    /// Places unit-space `q`/`n` with explicit sculpt `s` + ripple `d`.
    fn place(&self, q: [f32; 3], n: [f32; 3], s: f32, d: f32) -> [f32; 3] {
        let f = |q: f32, n: f32| {
            (q * BASE_SHARE + n * (SCULPT_SHARE * s + RIPPLE_SHARE * d)) * self.breath * self.inset
        };
        [
            self.center.x + f(q[0], n[0]) * self.half.x,
            self.center.y + f(q[1], n[1]) * self.half.y,
            self.center.z + f(q[2], n[2]) * self.half.z,
        ]
    }

    /// The world-space outward direction of the rest surface at chart normal
    /// `n` — the correct normal for a `half`-scaled surface is `n ⊘ half`
    /// (inverse-transpose scaling). Used to orient the grid-derived normals
    /// and as the fallback where the grid degenerates (poles, apex).
    fn rest_dir(&self, n: [f32; 3]) -> Vec3 {
        Vec3::new(n[0] / self.half.x, n[1] / self.half.y, n[2] / self.half.z).normalized()
    }

    /// The raw ripple displacement at chart position (`u`, `t`): partial `k`
    /// spins in `cos(k·θ)` standing-wave lobes around the cross-section on top
    /// of its `k` humps along the length — surface modes, like a ringing bell.
    /// Unclamped and untapered; callers scale and clamp.
    fn ripple_at(&self, u: f32, t: f32) -> f32 {
        let x = u.clamp(0.0, 1.0) * SHELL_U as f32;
        let i = (x as usize).min(SHELL_U - 1);
        let frac = x - i as f32;
        let mut d = 0.0;
        for (k, row) in self.bases.iter().enumerate().take(self.count) {
            let base = row[i] * (1.0 - frac) + row[i + 1] * frac;
            d += base * (std::f32::consts::TAU * (k + 1) as f32 * t).cos();
        }
        d
    }

    /// A lateral-surface point at chart position (`u`, `t`), in world.
    /// `taper` is the local cross-section radius fraction (1 on a box, the
    /// ring radius on a sphere, the section size on a pyramid): the angular
    /// lobes fade with it, so poles and apexes stay pinned instead of
    /// fanning apart. The clamp is load-bearing — filter resonance can push
    /// the summed partials past 1.
    fn world(&self, q: [f32; 3], n: [f32; 3], u: f32, t: f32, taper: f32) -> [f32; 3] {
        let d = (taper * self.ripple_at(u, t)).clamp(-1.0, 1.0);
        self.place(q, n, self.sculpt.sample(u, t), d)
    }

    /// A cap/base point at length `u` and perimeter position `t` — the sculpt
    /// chart is degenerate on the caps, so it carries ripples but no sculpt.
    fn world_cap(&self, q: [f32; 3], n: [f32; 3], u: f32, t: f32) -> [f32; 3] {
        self.place(q, n, 0.0, self.ripple_at(u, t).clamp(-1.0, 1.0))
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
/// (⌘-drag) plus the sound's ripples — partial `k` ripples the surface in `k`
/// humps along the length *and* `k` lobes around the cross-section, at its
/// filtered amplitude. More depth = more ripple orders, a closed filter
/// smooths the surface, drive sharpens it, the envelope shapes it along the
/// length at literal loop time, and the LFO's amp dip breathes the whole
/// form. Always inside `center ± half`.
pub fn push_primitive_shell(
    out: &mut Vec<Vertex>,
    primitive: Primitive,
    center: Vec3,
    half: Vec3,
    motion: &SurfaceMotion<'_>,
    color: [f32; 4],
) {
    let bases = ripple_bases(motion);
    let frame = ShellFrame {
        center,
        half,
        breath: motion.breath.clamp(0.0, 1.0),
        inset: 1.0,
        bases: &bases,
        count: motion.count.clamp(1, MAX_FORM_PARTIALS),
        sculpt: motion.sculpt,
    };
    match primitive {
        Primitive::Sphere => push_sphere_shell(out, &frame, color),
        Primitive::Box => push_box_shell(out, &frame, color),
        Primitive::Pyramid => push_pyramid_shell(out, &frame, color),
    }
}

/// Appends the shape's **solid** in `color`: the same displaced surface as
/// [`push_primitive_shell`], but as a lit triangle grid — per-vertex normals
/// come from grid neighbors, so ripples and sculpt bumps shade for real. The
/// solid sits at [`SOLID_INSET`] of the shell's offset so the wire detail
/// drawn over it never z-fights. Always inside `center ± half`.
pub fn push_primitive_solid(
    out: &mut Vec<SolidVertex>,
    primitive: Primitive,
    center: Vec3,
    half: Vec3,
    motion: &SurfaceMotion<'_>,
    color: [f32; 4],
) {
    let bases = ripple_bases(motion);
    let frame = ShellFrame {
        center,
        half,
        breath: motion.breath.clamp(0.0, 1.0),
        inset: SOLID_INSET,
        bases: &bases,
        count: motion.count.clamp(1, MAX_FORM_PARTIALS),
        sculpt: motion.sculpt,
    };
    match primitive {
        Primitive::Sphere => push_sphere_solid(out, &frame, color),
        Primitive::Box => push_box_solid(out, &frame, color),
        Primitive::Pyramid => push_pyramid_solid(out, &frame, color),
    }
}

/// Appends a `rows × cols` surface grid as lit triangles: `sample(i, j)`
/// returns a world point plus the rest surface's outward direction there.
/// Normals are central/one-sided differences of the grid itself (cross of the
/// two tangents) — no extra surface evaluations — oriented outward by the rest
/// direction, which also substitutes where the grid degenerates (poles/apex).
/// `wrap` closes the column direction (cross-sections); two triangles per quad.
fn push_grid_solid(
    out: &mut Vec<SolidVertex>,
    rows: usize,
    cols: usize,
    wrap: bool,
    sample: impl Fn(usize, usize) -> ([f32; 3], Vec3),
    color: [f32; 4],
) {
    let mut points = vec![[0.0f32; 3]; rows * cols];
    let mut rest = vec![Vec3::new(0.0, 0.0, 0.0); rows * cols];
    let at = |i: usize, j: usize| i * cols + j;
    for i in 0..rows {
        for j in 0..cols {
            let (p, r) = sample(i, j);
            points[at(i, j)] = p;
            rest[at(i, j)] = r;
        }
    }

    let p = |i: usize, j: usize| {
        let v = points[at(i, j)];
        Vec3::new(v[0], v[1], v[2])
    };
    let mut normals = vec![[0.0f32; 3]; rows * cols];
    for i in 0..rows {
        for j in 0..cols {
            // Tangent along the rows (one-sided at the boundary rows).
            let ta = p((i + 1).min(rows - 1), j) - p(i.saturating_sub(1), j);
            // Tangent along the columns (wrapping when the section is closed).
            let tb = if wrap {
                p(i, (j + 1) % cols) - p(i, (j + cols - 1) % cols)
            } else {
                p(i, (j + 1).min(cols - 1)) - p(i, j.saturating_sub(1))
            };
            let mut n = ta.cross(tb);
            let out_dir = rest[at(i, j)];
            if n.dot(n) < 1e-12 {
                // Degenerate cell (pole/apex): fall back to the rest normal.
                n = out_dir;
            } else if n.dot(out_dir) < 0.0 {
                n = Vec3::new(-n.x, -n.y, -n.z);
            }
            let n = n.normalized();
            normals[at(i, j)] = [n.x, n.y, n.z];
        }
    }

    let quads_j = if wrap { cols } else { cols - 1 };
    for i in 0..rows - 1 {
        for j in 0..quads_j {
            let j1 = (j + 1) % cols;
            let quad = [(i, j), (i + 1, j), (i + 1, j1), (i, j1)];
            for &(ci, cj) in &[quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]] {
                out.push(SolidVertex {
                    pos: points[at(ci, cj)],
                    normal: normals[at(ci, cj)],
                    color,
                });
            }
        }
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
        frame.world(q, q, u, t, r)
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
                *p = frame.world([-1.0 + 2.0 * u, cy, cz], n, u, t, 1.0);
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
            *p = frame.world([x, yz[0], yz[1]], [0.0, n[0], n[1]], u, t, 1.0);
        }
        push_path(out, &ring, true, color);
    }
    // End caps at u = 0 and 1: a 3-line grid each way (6 segments per cap),
    // displaced along ±X; each endpoint rides its own perimeter lobe.
    for (u, nx) in [(0.0, -1.0), (1.0, 1.0)] {
        let n = [nx, 0.0, 0.0];
        for w in [-0.5f32, 0.0, 0.5] {
            for (a, b) in [([nx, w, -1.0], [nx, w, 1.0]), ([nx, -1.0, w], [nx, 1.0, w])] {
                push_path(
                    out,
                    &[
                        frame.world_cap(a, n, u, square_perimeter_inv(a[1], a[2])),
                        frame.world_cap(b, n, u, square_perimeter_inv(b[1], b[2])),
                    ],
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
                *p = frame.world(q, n, (q[0] + 1.0) * 0.5, t, (1.0 - q[1]) * 0.5);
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
            *p = frame.world(q, n, (q[0] + 1.0) * 0.5, t, size);
        }
        push_path(out, &ring, true, color);
    }
    // Base grid: 3 lines each way (6 segments), displaced downward (ripples
    // only). Each endpoint samples its own length coordinate + perimeter lobe.
    let n = [0.0, -1.0, 0.0];
    for w in [-0.5f32, 0.0, 0.5] {
        for (a, b) in [
            ([w, -1.0, -1.0], [w, -1.0, 1.0]), // along Z at fixed length
            ([-1.0, -1.0, w], [1.0, -1.0, w]), // along the length
        ] {
            push_path(
                out,
                &[
                    frame.world_cap(a, n, (a[0] + 1.0) * 0.5, square_perimeter_inv(a[0], a[2])),
                    frame.world_cap(b, n, (b[0] + 1.0) * 0.5, square_perimeter_inv(b[0], b[2])),
                ],
                false,
                color,
            );
        }
    }
}

/// Sphere solid: the lateral grid over the same chart as the wire shell
/// (u = polar fraction pole-to-pole on ±X, t = angle around). The pole rows
/// collapse — their quads emit as triangles and the normals fall back to the
/// chart's rest direction.
fn push_sphere_solid(out: &mut Vec<SolidVertex>, frame: &ShellFrame<'_>, color: [f32; 4]) {
    push_grid_solid(
        out,
        SOLID_U + 1,
        SOLID_T,
        true,
        |i, j| {
            let a = i as f32 / SOLID_U as f32;
            let b = j as f32 / SOLID_T as f32;
            let angle = std::f32::consts::TAU * b;
            let (x, r) = (
                -(std::f32::consts::PI * a).cos(),
                (std::f32::consts::PI * a).sin(),
            );
            let q = [x, r * angle.cos(), r * angle.sin()];
            (frame.world(q, q, a, b, r), frame.rest_dir(q))
        },
        color,
    );
}

/// Box solid: the lateral grid around the square perimeter (corners are
/// sampled exactly — `SOLID_T` is a multiple of 4; the differences round the
/// shading there slightly, which reads as a soft bevel), plus one flat quad
/// per end cap (rigid profile displacement keeps caps planar).
fn push_box_solid(out: &mut Vec<SolidVertex>, frame: &ShellFrame<'_>, color: [f32; 4]) {
    push_grid_solid(
        out,
        SOLID_U + 1,
        SOLID_T,
        true,
        |i, j| {
            let a = i as f32 / SOLID_U as f32;
            let b = j as f32 / SOLID_T as f32;
            let (yz, n2) = square_perimeter(b);
            let q = [-1.0 + 2.0 * a, yz[0], yz[1]];
            let n = [0.0, n2[0], n2[1]];
            (frame.world(q, n, a, b, 1.0), frame.rest_dir(n))
        },
        color,
    );
    for (u, nx) in [(0.0, -1.0), (1.0, 1.0)] {
        let n = [nx, 0.0, 0.0];
        push_grid_solid(
            out,
            2,
            2,
            false,
            |i, j| {
                let y = -1.0 + 2.0 * i as f32;
                let z = -1.0 + 2.0 * j as f32;
                (
                    frame.world_cap([nx, y, z], n, u, square_perimeter_inv(y, z)),
                    frame.rest_dir(n),
                )
            },
            color,
        );
    }
}

/// Pyramid solid: the lateral grid over shrinking square cross-sections (the
/// apex row collapses; normals fall back to the face normals there), plus the
/// base strip — the base ripples along the length, so it gets a full row of
/// quads rather than one flat one.
fn push_pyramid_solid(out: &mut Vec<SolidVertex>, frame: &ShellFrame<'_>, color: [f32; 4]) {
    push_grid_solid(
        out,
        SOLID_U + 1,
        SOLID_T,
        true,
        |i, j| {
            let a = i as f32 / SOLID_U as f32;
            let b = j as f32 / SOLID_T as f32;
            let y = -1.0 + 2.0 * a;
            let size = (1.0 - y) * 0.5;
            let (xz, sn) = square_perimeter(b);
            let q = [xz[0] * size, y, xz[1] * size];
            let n = pyramid_face_normal(sn[0], sn[1]);
            (
                frame.world(q, n, (q[0] + 1.0) * 0.5, b, size),
                frame.rest_dir(n),
            )
        },
        color,
    );
    let n = [0.0, -1.0, 0.0];
    push_grid_solid(
        out,
        SOLID_U + 1,
        2,
        false,
        |i, j| {
            let x = -1.0 + 2.0 * (i as f32 / SOLID_U as f32);
            let z = -1.0 + 2.0 * j as f32;
            (
                frame.world_cap([x, -1.0, z], n, (x + 1.0) * 0.5, square_perimeter_inv(x, z)),
                frame.rest_dir(n),
            )
        },
        color,
    );
}

/// Appends a resize handle at `center`: a small solid octahedron of radius `r`
/// (8 flat-shaded triangles), drawn via the solid pipeline.
pub fn push_handle_octahedron(out: &mut Vec<SolidVertex>, center: Vec3, r: f32, color: [f32; 4]) {
    let tip = |axis: usize, sign: f32| -> [f32; 3] {
        let mut p = [center.x, center.y, center.z];
        p[axis] += sign * r;
        p
    };
    let inv = 1.0 / 3.0f32.sqrt();
    for sx in [-1.0f32, 1.0] {
        for sy in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                let normal = [sx * inv, sy * inv, sz * inv];
                for pos in [tip(0, sx), tip(1, sy), tip(2, sz)] {
                    out.push(SolidVertex { pos, normal, color });
                }
            }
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
