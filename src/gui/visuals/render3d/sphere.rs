//! A UV-sphere wireframe: unit-sphere vertex positions plus line-segment indices
//! (latitude + longitude grid lines). The wire mesh is displaced by the sound in
//! the shader, so it needs no depth buffer to read as a 3D shape.

/// Builds a wireframe sphere with `stacks` latitude bands and `slices`
/// longitude segments. Returns `(positions, indices)` where `positions` is
/// `3 × f32` per vertex (a point on the unit sphere) and `indices` are `u16`
/// pairs describing line segments.
pub fn wire_sphere(stacks: usize, slices: usize) -> (Vec<f32>, Vec<u16>) {
    let mut positions = Vec::with_capacity((stacks + 1) * (slices + 1) * 3);
    for i in 0..=stacks {
        let phi = std::f32::consts::PI * i as f32 / stacks as f32;
        for j in 0..=slices {
            let theta = std::f32::consts::TAU * j as f32 / slices as f32;
            positions.push(phi.sin() * theta.cos());
            positions.push(phi.cos());
            positions.push(phi.sin() * theta.sin());
        }
    }

    let vertex = |i: usize, j: usize| (i * (slices + 1) + j) as u16;
    let mut indices = Vec::new();
    for i in 0..=stacks {
        for j in 0..=slices {
            // Latitude line to the next slice.
            if j < slices {
                indices.push(vertex(i, j));
                indices.push(vertex(i, j + 1));
            }
            // Longitude line to the next stack.
            if i < stacks {
                indices.push(vertex(i, j));
                indices.push(vertex(i + 1, j));
            }
        }
    }
    (positions, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertices_lie_on_the_unit_sphere() {
        let (positions, indices) = wire_sphere(8, 12);
        assert_eq!(positions.len(), (8 + 1) * (12 + 1) * 3);
        for p in positions.chunks_exact(3) {
            let r = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            assert!((r - 1.0).abs() < 1e-4, "off the unit sphere: r={r}");
        }
        // Every index addresses a real vertex, and they come in pairs (lines).
        assert_eq!(indices.len() % 2, 0);
        let vertex_count = (positions.len() / 3) as u16;
        assert!(indices.iter().all(|&i| i < vertex_count));
    }
}
