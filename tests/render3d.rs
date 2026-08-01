//! Stage-viewport math integration tests: the hand-written `Vec3`/`Mat4`, the
//! orbit camera, and the stage line mesh. The GPU side isn't exercised here —
//! only the pure math beneath it.

use cymatik::gui::visuals::render3d::camera::{Mat4, OrbitCamera, Vec3};
use cymatik::gui::visuals::render3d::mesh::{self, HALF_X, HALF_Y, HALF_Z};

/// Perspective-divides a homogeneous clip-space point to NDC.
fn ndc(clip: [f32; 4]) -> [f32; 3] {
    [clip[0] / clip[3], clip[1] / clip[3], clip[2] / clip[3]]
}

#[test]
fn vec3_cross_follows_right_hand_rule() {
    let x = Vec3::new(1.0, 0.0, 0.0);
    let y = Vec3::new(0.0, 1.0, 0.0);
    assert_eq!(x.cross(y), Vec3::new(0.0, 0.0, 1.0));
    assert_eq!(y.cross(x), Vec3::new(0.0, 0.0, -1.0));
}

#[test]
fn identity_multiplication_is_neutral() {
    let m = Mat4::perspective(0.9, 1.5, 0.1, 100.0);
    assert_eq!(Mat4::IDENTITY * m, m);
    assert_eq!(m * Mat4::IDENTITY, m);
}

#[test]
fn look_at_moves_the_eye_to_the_origin() {
    let view = Mat4::look_at(
        Vec3::new(0.0, 0.0, 5.0),
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
    );
    // The world origin lands 5 units down the camera's -Z (in front of it).
    let p = view.transform_point(Vec3::new(0.0, 0.0, 0.0));
    assert!((p[0]).abs() < 1e-5 && (p[1]).abs() < 1e-5);
    assert!((p[2] - -5.0).abs() < 1e-5);
    // The eye itself lands at the camera origin.
    let e = view.transform_point(Vec3::new(0.0, 0.0, 5.0));
    assert!(e[..3].iter().all(|c| c.abs() < 1e-5));
}

#[test]
fn perspective_maps_near_and_far_to_wgpu_depth_range() {
    let (near, far) = (0.1, 100.0);
    let proj = Mat4::perspective(0.9, 1.0, near, far);
    // Points on the camera's -Z axis at the clip distances → depth 0 and 1.
    let at = |z: f32| ndc(proj.transform_point(Vec3::new(0.0, 0.0, z)))[2];
    assert!((at(-near) - 0.0).abs() < 1e-5);
    assert!((at(-far) - 1.0).abs() < 1e-3);
}

#[test]
fn view_proj_centers_the_stage_origin_from_any_angle() {
    for (yaw, pitch) in [(0.0, 0.0), (0.6, 0.35), (-2.0, 1.2), (3.0, -1.0)] {
        let cam = OrbitCamera {
            yaw,
            pitch,
            ..OrbitCamera::default()
        };
        // The camera always looks at the origin, so it projects to NDC center.
        let p = ndc(cam.view_proj(1.5).transform_point(Vec3::new(0.0, 0.0, 0.0)));
        assert!(
            p[0].abs() < 1e-4 && p[1].abs() < 1e-4,
            "yaw {yaw} pitch {pitch}"
        );
    }
}

#[test]
fn orbit_camera_eye_keeps_its_distance() {
    let mut cam = OrbitCamera::default();
    cam.orbit(123.0, -45.0);
    let e = cam.eye();
    let len = (e.x * e.x + e.y * e.y + e.z * e.z).sqrt();
    assert!((len - cam.distance).abs() < 1e-4);
}

#[test]
fn orbit_clamps_pitch_and_zoom_clamps_distance() {
    let mut cam = OrbitCamera::default();
    cam.orbit(0.0, 1e6);
    assert!(cam.pitch <= 1.5 + 1e-6);
    cam.orbit(0.0, -1e6);
    assert!(cam.pitch >= -1.5 - 1e-6);

    cam.zoom(1e6);
    let near = cam.distance;
    cam.zoom(-1e6);
    let far = cam.distance;
    assert!(near < far, "zoom in must end closer than zoom out");
    assert!(near >= 2.0 - 1e-6 && far <= 15.0 + 1e-6);
}

#[test]
fn stage_mesh_is_a_line_list_inside_the_box() {
    let v = mesh::stage_lines();
    // Line list: an even vertex count, and at least the 12 box edges.
    assert_eq!(v.len() % 2, 0);
    assert!(v.len() >= 24);
    for vert in &v {
        let [x, y, z] = vert.pos;
        assert!(x.abs() <= HALF_X && y.abs() <= HALF_Y && z.abs() <= HALF_Z);
        assert!(vert.shade > 0.0 && vert.shade <= 1.0);
    }
}

#[test]
fn stage_mesh_contains_all_box_corners() {
    let v = mesh::stage_lines();
    for sx in [-HALF_X, HALF_X] {
        for sy in [-HALF_Y, HALF_Y] {
            for sz in [-HALF_Z, HALF_Z] {
                assert!(
                    v.iter().any(|vert| vert.pos == [sx, sy, sz]),
                    "missing corner ({sx}, {sy}, {sz})"
                );
            }
        }
    }
}
