//! Minimal 4×4 matrix math for the 3D camera (column-major, wgpu conventions:
//! right-handed, clip-space depth in `[0, 1]`). Just enough to build a
//! model-view-projection matrix for a rotating shape.

/// A column-major 4×4 matrix: `m[col * 4 + row]`.
pub type Mat4 = [f32; 16];

/// The identity matrix.
pub fn identity() -> Mat4 {
    let mut m = [0.0; 16];
    m[0] = 1.0;
    m[5] = 1.0;
    m[10] = 1.0;
    m[15] = 1.0;
    m
}

/// Matrix product `a · b` (apply `b` first, then `a`).
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [0.0; 16];
    for col in 0..4 {
        for row in 0..4 {
            let mut sum = 0.0;
            for k in 0..4 {
                sum += a[k * 4 + row] * b[col * 4 + k];
            }
            out[col * 4 + row] = sum;
        }
    }
    out
}

/// Right-handed perspective projection with clip-space depth in `[0, 1]`.
pub fn perspective(fovy_rad: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let h = 1.0 / (fovy_rad * 0.5).tan();
    let w = h / aspect;
    let r = far / (near - far);
    let mut m = [0.0; 16];
    m[0] = w;
    m[5] = h;
    m[10] = r;
    m[11] = -1.0;
    m[14] = r * near;
    m
}

/// Translation matrix.
pub fn translation(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = identity();
    m[12] = x;
    m[13] = y;
    m[14] = z;
    m
}

/// Rotation about the Y axis.
pub fn rotation_y(a: f32) -> Mat4 {
    let (s, c) = a.sin_cos();
    let mut m = identity();
    m[0] = c;
    m[2] = -s;
    m[8] = s;
    m[10] = c;
    m
}

/// Rotation about the X axis.
pub fn rotation_x(a: f32) -> Mat4 {
    let (s, c) = a.sin_cos();
    let mut m = identity();
    m[5] = c;
    m[6] = s;
    m[9] = -s;
    m[10] = c;
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: &Mat4, b: &Mat4) {
        for i in 0..16 {
            assert!(
                (a[i] - b[i]).abs() < 1e-5,
                "index {i}: {} vs {}",
                a[i],
                b[i]
            );
        }
    }

    #[test]
    fn identity_is_multiplicative_unit() {
        let id = identity();
        let m = translation(1.0, 2.0, 3.0);
        approx(&mul(&id, &m), &m);
        approx(&mul(&m, &id), &m);
    }

    #[test]
    fn zero_rotation_is_identity() {
        approx(&rotation_x(0.0), &identity());
        approx(&rotation_y(0.0), &identity());
    }

    #[test]
    fn rotation_y_is_periodic() {
        approx(&rotation_y(std::f32::consts::TAU), &identity());
    }

    #[test]
    fn perspective_is_finite_and_shaped() {
        let p = perspective(std::f32::consts::FRAC_PI_4, 1.5, 0.1, 100.0);
        assert!(p.iter().all(|v| v.is_finite()));
        // Right-handed perspective looks down -z: m[11] == -1.
        assert_eq!(p[11], -1.0);
        assert!(p[0] > 0.0 && p[5] > 0.0);
    }
}
