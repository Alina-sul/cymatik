//! Hand-written 3D camera math: a minimal `Vec3`/`Mat4` (column-major, wgpu
//! clip conventions) and the orbit camera that views the stage. No math crate
//! on purpose — the project's point is to build and understand the machinery.

/// A 3D vector; just enough operations for the camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl std::ops::Sub for Vec3 {
    type Output = Self;

    /// Component-wise difference.
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl std::ops::Add for Vec3 {
    type Output = Self;

    /// Component-wise sum.
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl Vec3 {
    /// Builds a vector from its components.
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Dot product with `rhs`.
    pub fn dot(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    /// Cross product `self × rhs` (right-handed).
    pub fn cross(self, rhs: Self) -> Self {
        Self::new(
            self.y * rhs.z - self.z * rhs.y,
            self.z * rhs.x - self.x * rhs.z,
            self.x * rhs.y - self.y * rhs.x,
        )
    }

    /// The vector scaled to unit length (unchanged if near-zero).
    pub fn normalized(self) -> Self {
        let len = self.dot(self).sqrt();
        if len > 1e-6 {
            Self::new(self.x / len, self.y / len, self.z / len)
        } else {
            self
        }
    }
}

/// A 4×4 matrix stored as **columns** (`cols[c][r]`), matching WGSL's
/// `mat4x4<f32>` memory layout so it can be written into a uniform directly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4 {
    pub cols: [[f32; 4]; 4],
}

impl Mat4 {
    /// The identity matrix.
    pub const IDENTITY: Self = Self {
        cols: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };

    /// Transforms `v` as a point (w = 1), returning the homogeneous result.
    pub fn transform_point(self, v: Vec3) -> [f32; 4] {
        let mut out = [0.0; 4];
        for (r, o) in out.iter_mut().enumerate() {
            *o = self.cols[0][r] * v.x
                + self.cols[1][r] * v.y
                + self.cols[2][r] * v.z
                + self.cols[3][r];
        }
        out
    }

    /// Right-handed perspective projection with wgpu's `[0, 1]` clip depth.
    ///
    /// `fov_y` is the vertical field of view in radians; `aspect` is
    /// width / height; `near`/`far` are the positive clip distances.
    pub fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> Self {
        let f = 1.0 / (fov_y * 0.5).tan();
        let mut m = Self {
            cols: [[0.0; 4]; 4],
        };
        m.cols[0][0] = f / aspect;
        m.cols[1][1] = f;
        m.cols[2][2] = far / (near - far);
        m.cols[2][3] = -1.0;
        m.cols[3][2] = near * far / (near - far);
        m
    }

    /// Right-handed view matrix looking from `eye` toward `target`.
    ///
    /// `up` is the world-up hint (not required to be orthogonal to the view
    /// direction). Returns the transform world → camera space.
    pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Self {
        let fwd = (target - eye).normalized();
        let right = fwd.cross(up).normalized();
        let cam_up = right.cross(fwd);
        Self {
            cols: [
                [right.x, cam_up.x, -fwd.x, 0.0],
                [right.y, cam_up.y, -fwd.y, 0.0],
                [right.z, cam_up.z, -fwd.z, 0.0],
                [-right.dot(eye), -cam_up.dot(eye), fwd.dot(eye), 1.0],
            ],
        }
    }
}

impl std::ops::Mul for Mat4 {
    type Output = Self;

    /// Matrix product `self * rhs` (applies `rhs` first).
    fn mul(self, rhs: Self) -> Self {
        let mut cols = [[0.0; 4]; 4];
        for (c, col) in cols.iter_mut().enumerate() {
            for (r, out) in col.iter_mut().enumerate() {
                *out = (0..4).map(|k| self.cols[k][r] * rhs.cols[c][k]).sum();
            }
        }
        Self { cols }
    }
}

/// Default orbit angle around Y, radians — a slight three-quarter view.
const DEFAULT_YAW: f32 = 0.6;
/// Default elevation angle, radians — looking gently down at the stage.
const DEFAULT_PITCH: f32 = 0.35;
/// Default eye distance from the stage center.
const DEFAULT_DISTANCE: f32 = 6.5;
/// Pitch limit keeping the camera off the poles (radians).
const PITCH_LIMIT: f32 = 1.5;
/// Zoom limits for the eye distance.
const DISTANCE_RANGE: std::ops::RangeInclusive<f32> = 2.5..=22.0;
/// Vertical field of view (radians).
const FOV_Y: f32 = 0.9;
/// Near / far clip distances.
const CLIP: (f32, f32) = (0.1, 100.0);

/// An orbit camera around the stage center: yaw/pitch angles plus a distance,
/// always looking at the origin with +Y up.
#[derive(Clone, Copy, Debug)]
pub struct OrbitCamera {
    /// Rotation around the Y axis, radians.
    pub yaw: f32,
    /// Elevation above the XZ plane, radians (clamped off the poles).
    pub pitch: f32,
    /// Eye distance from the origin (clamped to `DISTANCE_RANGE`).
    pub distance: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            yaw: DEFAULT_YAW,
            pitch: DEFAULT_PITCH,
            distance: DEFAULT_DISTANCE,
        }
    }
}

impl OrbitCamera {
    /// Applies a drag delta (screen points) to the orbit angles.
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        const SENSITIVITY: f32 = 0.01;
        self.yaw -= dx * SENSITIVITY;
        self.pitch = (self.pitch + dy * SENSITIVITY).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// Applies scroll input as an exponential zoom (positive = closer).
    pub fn zoom(&mut self, scroll: f32) {
        const SENSITIVITY: f32 = 0.002;
        self.distance = (self.distance * (-scroll * SENSITIVITY).exp())
            .clamp(*DISTANCE_RANGE.start(), *DISTANCE_RANGE.end());
    }

    /// The eye position implied by the current yaw/pitch/distance.
    pub fn eye(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(
            self.distance * cp * sy,
            self.distance * sp,
            self.distance * cp * cy,
        )
    }

    /// The combined view-projection matrix for a viewport of `aspect` ratio.
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let proj = Mat4::perspective(FOV_Y, aspect.max(1e-3), CLIP.0, CLIP.1);
        let view = Mat4::look_at(
            self.eye(),
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        );
        proj * view
    }

    /// The world-space ray under a viewport position, for picking.
    ///
    /// `ndc_x`/`ndc_y` are the position in normalized device coordinates
    /// (`[-1, 1]`, y up); `aspect` is the viewport's width / height.
    pub fn pick_ray(&self, ndc_x: f32, ndc_y: f32, aspect: f32) -> Ray {
        let eye = self.eye();
        // The camera basis, mirroring `Mat4::look_at` toward the origin.
        let fwd = (Vec3::new(0.0, 0.0, 0.0) - eye).normalized();
        let right = fwd.cross(Vec3::new(0.0, 1.0, 0.0)).normalized();
        let up = right.cross(fwd);
        // A pixel's view-space offsets scale with the frustum's half-extents.
        let half_h = (FOV_Y * 0.5).tan();
        let half_w = half_h * aspect;
        let dir = Vec3::new(
            fwd.x + right.x * ndc_x * half_w + up.x * ndc_y * half_h,
            fwd.y + right.y * ndc_x * half_w + up.y * ndc_y * half_h,
            fwd.z + right.z * ndc_x * half_w + up.z * ndc_y * half_h,
        );
        Ray {
            origin: eye,
            dir: dir.normalized(),
        }
    }
}

/// A world-space ray: origin plus unit direction.
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub origin: Vec3,
    pub dir: Vec3,
}

impl Ray {
    /// The point `t` units along the ray.
    pub fn at(&self, t: f32) -> Vec3 {
        Vec3::new(
            self.origin.x + self.dir.x * t,
            self.origin.y + self.dir.y * t,
            self.origin.z + self.dir.z * t,
        )
    }

    /// Distance along the ray to the axis-aligned box `center ± half`
    /// (slab method), or `None` if it misses or lies entirely behind.
    pub fn hit_box(&self, center: Vec3, half: Vec3) -> Option<f32> {
        let (mut t_min, mut t_max) = (f32::NEG_INFINITY, f32::INFINITY);
        for (o, d, c, h) in [
            (self.origin.x, self.dir.x, center.x, half.x),
            (self.origin.y, self.dir.y, center.y, half.y),
            (self.origin.z, self.dir.z, center.z, half.z),
        ] {
            if d.abs() < 1e-8 {
                // Parallel to this slab: inside it or a clean miss.
                if (o - c).abs() > h {
                    return None;
                }
                continue;
            }
            let (t0, t1) = ((c - h - o) / d, (c + h - o) / d);
            t_min = t_min.max(t0.min(t1));
            t_max = t_max.min(t0.max(t1));
        }
        // Front-face distance, or 0 when the origin is inside the box.
        (t_min <= t_max && t_max >= 0.0).then(|| t_min.max(0.0))
    }

    /// The signed offset along the axis line `origin + s·ê_axis` of the point
    /// closest to this ray (standard closest-point-between-lines; when the ray
    /// is parallel to the axis, the projection of the ray's origin). Used by
    /// the resize handles: `|s|` is the half-extent under the pointer.
    /// `axis` is 0/1/2 for X/Y/Z.
    pub fn closest_axis_param(&self, origin: Vec3, axis: usize) -> f32 {
        let u = match axis {
            0 => Vec3::new(1.0, 0.0, 0.0),
            1 => Vec3::new(0.0, 1.0, 0.0),
            _ => Vec3::new(0.0, 0.0, 1.0),
        };
        let w = self.origin - origin;
        let b = self.dir.dot(u);
        let (d, e) = (self.dir.dot(w), u.dot(w));
        let denom = 1.0 - b * b;
        if denom < 1e-6 {
            return e;
        }
        // Solve ∂/∂t = ∂/∂s = 0 of |w + t·dir − s·u|² (dir is unit length).
        let t = (b * e - d) / denom;
        e + b * t
    }

    /// The point where the ray crosses the plane `axis = value`, or `None`
    /// when (near-)parallel or the crossing lies behind the origin.
    /// `axis` is 0/1/2 for X/Y/Z.
    pub fn hit_axis_plane(&self, axis: usize, value: f32) -> Option<Vec3> {
        let (o, d) = match axis {
            0 => (self.origin.x, self.dir.x),
            1 => (self.origin.y, self.dir.y),
            _ => (self.origin.z, self.dir.z),
        };
        if d.abs() < 1e-6 {
            return None;
        }
        let t = (value - o) / d;
        (t >= 0.0).then(|| self.at(t))
    }
}
