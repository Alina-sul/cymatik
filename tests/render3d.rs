//! Stage-viewport math integration tests: the hand-written `Vec3`/`Mat4`, the
//! orbit camera, ray picking, the scene model, and the stage line mesh. The
//! GPU side isn't exercised here — only the pure math beneath it.

use cymatik::dsp::config;
use cymatik::dsp::form::{Primitive, SculptField};
use cymatik::dsp::osc::Waveform;
use cymatik::dsp::stage::{StageSnapshot, bin_freq};
use cymatik::gui::visuals::render3d::camera::{Mat4, OrbitCamera, Ray, Vec3};
use cymatik::gui::visuals::render3d::mesh::{self, HALF_X, HALF_Y, HALF_Z};
use cymatik::gui::visuals::render3d::scene::{MAX_SHAPES, Scene, Shape};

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
    assert!(near >= 2.5 - 1e-6 && far <= 22.0 + 1e-6);
}

/// The stage frame built in an arbitrary accent color.
fn stage_mesh() -> Vec<mesh::Vertex> {
    let mut v = Vec::new();
    mesh::push_stage_lines(&mut v, [0.9, 0.4, 0.8]);
    v
}

#[test]
fn stage_mesh_is_a_line_list_inside_the_box() {
    let v = stage_mesh();
    // Line list: an even vertex count matching the declared capacity constant.
    assert_eq!(v.len() % 2, 0);
    assert_eq!(v.len(), mesh::STAGE_VERTICES);
    for vert in &v {
        let [x, y, z] = vert.pos;
        assert!(x.abs() <= HALF_X && y.abs() <= HALF_Y && z.abs() <= HALF_Z);
        // Accent carried through; alpha distinguishes edges from the dim grid.
        assert_eq!(vert.color[..3], [0.9, 0.4, 0.8]);
        assert!(vert.color[3] > 0.0 && vert.color[3] <= 1.0);
    }
    // Both alpha tiers are present (bright edges + dim grid).
    let alphas: Vec<f32> = v.iter().map(|vert| vert.color[3]).collect();
    assert!(alphas.contains(&1.0) && alphas.iter().any(|&a| a < 1.0));
}

#[test]
fn stage_mesh_contains_all_box_corners() {
    let v = stage_mesh();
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

#[test]
fn pitch_bin_spans_the_stage_height() {
    use cymatik::gui::visuals::render3d::scene::pitch_bin;
    assert_eq!(pitch_bin(-HALF_Y), 0);
    assert_eq!(pitch_bin(HALF_Y), config::STAGE_PITCH_BINS - 1);
    assert_eq!(pitch_bin(0.0), config::STAGE_PITCH_BINS / 2);
    // Bins increase monotonically with height.
    assert!(pitch_bin(-0.5) < pitch_bin(0.5));
}

// --- Ray picking (Phase B1) ---

#[test]
fn pick_ray_through_ndc_center_aims_at_the_origin() {
    let cam = OrbitCamera::default();
    // The center ray must hit a small box at the stage center from any angle.
    for (yaw, pitch) in [(0.0, 0.0), (0.6, 0.35), (-2.0, 1.2)] {
        let cam = OrbitCamera { yaw, pitch, ..cam };
        let ray = cam.pick_ray(0.0, 0.0, 1.5);
        let t = ray.hit_box(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.01, 0.01, 0.01));
        assert!(t.is_some(), "yaw {yaw} pitch {pitch}");
        assert!((t.unwrap() - cam.distance).abs() < 0.02);
    }
}

#[test]
fn hit_box_reports_front_face_distance() {
    let ray = Ray {
        origin: Vec3::new(-5.0, 0.0, 0.0),
        dir: Vec3::new(1.0, 0.0, 0.0),
    };
    let t = ray.hit_box(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0));
    assert!((t.unwrap() - 4.0).abs() < 1e-5);
}

#[test]
fn hit_box_misses_offset_and_behind_boxes() {
    let ray = Ray {
        origin: Vec3::new(-5.0, 0.0, 0.0),
        dir: Vec3::new(1.0, 0.0, 0.0),
    };
    // Above the ray (parallel slab miss) and fully behind the origin.
    assert!(
        ray.hit_box(Vec3::new(0.0, 3.0, 0.0), Vec3::new(1.0, 1.0, 1.0))
            .is_none()
    );
    assert!(
        ray.hit_box(Vec3::new(-9.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0))
            .is_none()
    );
}

#[test]
fn hit_box_from_inside_returns_zero() {
    let ray = Ray {
        origin: Vec3::new(0.0, 0.0, 0.0),
        dir: Vec3::new(1.0, 0.0, 0.0),
    };
    assert_eq!(
        ray.hit_box(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0)),
        Some(0.0)
    );
}

#[test]
fn hit_axis_plane_finds_the_crossing() {
    let ray = Ray {
        origin: Vec3::new(1.0, 5.0, 2.0),
        dir: Vec3::new(0.0, -1.0, 0.0),
    };
    let p = ray.hit_axis_plane(1, 0.0).unwrap();
    assert!((p.x - 1.0).abs() < 1e-6 && p.y.abs() < 1e-6 && (p.z - 2.0).abs() < 1e-6);
    // Parallel to the plane → no crossing.
    assert!(ray.hit_axis_plane(0, 2.0).is_none());
}

#[test]
fn closest_axis_param_tracks_the_pointer() {
    // A ray straight down through x = 0.7 meets the X axis line through the
    // origin closest at s = 0.7 — the half-extent a handle drag would set.
    let ray = Ray {
        origin: Vec3::new(0.7, 5.0, 0.0),
        dir: Vec3::new(0.0, -1.0, 0.0),
    };
    assert!((ray.closest_axis_param(Vec3::new(0.0, 0.0, 0.0), 0) - 0.7).abs() < 1e-5);
    // Offsetting the line's origin shifts the parameter accordingly.
    assert!((ray.closest_axis_param(Vec3::new(0.5, 0.0, 0.0), 0) - 0.2).abs() < 1e-5);
    // An oblique ray still lands on the closest point: from (2, 1, 0) toward
    // -Y, closest to the X axis at s = 2.
    let oblique = Ray {
        origin: Vec3::new(2.0, 1.0, 0.5),
        dir: Vec3::new(0.0, -1.0, 0.0),
    };
    assert!((oblique.closest_axis_param(Vec3::new(0.0, 0.0, 0.0), 0) - 2.0).abs() < 1e-5);
}

#[test]
fn closest_axis_param_parallel_ray_projects_the_origin() {
    // A ray running along the axis has no unique closest point — the guard
    // returns the projection of the ray's origin onto the axis line.
    let ray = Ray {
        origin: Vec3::new(3.0, 1.0, 0.0),
        dir: Vec3::new(1.0, 0.0, 0.0),
    };
    assert!((ray.closest_axis_param(Vec3::new(0.0, 0.0, 0.0), 0) - 3.0).abs() < 1e-5);
}

// --- Scene (Phase B1) ---

#[test]
fn add_bar_selects_and_caps_at_max_shapes() {
    let mut scene = Scene::default();
    for i in 0..MAX_SHAPES + 3 {
        scene.add_bar(Primitive::Sphere);
        if i < MAX_SHAPES {
            assert_eq!(scene.selected, Some(i));
        }
    }
    assert_eq!(scene.shapes.len(), MAX_SHAPES);
}

#[test]
fn added_bars_lie_inside_the_stage() {
    let mut scene = Scene::default();
    for _ in 0..MAX_SHAPES {
        scene.add_bar(Primitive::Sphere);
    }
    for s in &scene.shapes {
        assert!(s.center.x.abs() + s.half.x <= HALF_X + 1e-5);
        assert!(s.center.y.abs() + s.half.y <= HALF_Y + 1e-5);
        assert!(s.center.z.abs() + s.half.z <= HALF_Z + 1e-5);
    }
}

#[test]
fn delete_selected_removes_and_clears_selection() {
    let mut scene = Scene::default();
    scene.add_bar(Primitive::Sphere);
    scene.add_bar(Primitive::Sphere);
    scene.selected = Some(0);
    scene.delete_selected();
    assert_eq!(scene.shapes.len(), 1);
    assert_eq!(scene.selected, None);
    // Deleting with nothing selected is a no-op.
    scene.delete_selected();
    assert_eq!(scene.shapes.len(), 1);
}

#[test]
fn pick_returns_the_nearest_hit_shape() {
    let mut scene = Scene::default();
    let half = Vec3::new(0.2, 0.2, 0.2);
    scene.shapes.push(Shape::new(
        Primitive::Sphere,
        Vec3::new(1.0, 0.0, 0.0),
        half,
    )); // far
    scene.shapes.push(Shape::new(
        Primitive::Sphere,
        Vec3::new(-1.0, 0.0, 0.0),
        half,
    )); // near
    let ray = Ray {
        origin: Vec3::new(-5.0, 0.0, 0.0),
        dir: Vec3::new(1.0, 0.0, 0.0),
    };
    assert_eq!(scene.pick(&ray), Some(1));
    // A ray past every shape hits nothing.
    let miss = Ray {
        origin: Vec3::new(-5.0, 5.0, 0.0),
        dir: Vec3::new(1.0, 0.0, 0.0),
    };
    assert_eq!(scene.pick(&miss), None);
}

#[test]
fn clamp_to_stage_pulls_shapes_back_inside() {
    let mut s = Shape::new(
        Primitive::Sphere,
        Vec3::new(10.0, -10.0, 0.0),
        Vec3::new(0.4, 0.2, 0.2),
    );
    s.clamp_to_stage();
    assert!((s.center.x - (HALF_X - 0.4)).abs() < 1e-5);
    assert!((s.center.y - (-HALF_Y + 0.2)).abs() < 1e-5);
    // Oversized halves clamp to the stage's own extents.
    let mut big = Shape::new(
        Primitive::Sphere,
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(99.0, 99.0, 99.0),
    );
    big.clamp_to_stage();
    assert!(big.half.x <= HALF_X && big.half.y <= HALF_Y && big.half.z <= HALF_Z);
}

// --- Snapshot: scene → voice bank (Phase E) ---

#[test]
fn empty_scene_yields_no_present_voices() {
    let mut snap = StageSnapshot::default();
    snap.voices[0].present = true; // stale, must be cleared
    Scene::default().write_snapshot(&mut snap);
    assert!(!snap.any_present());
}

#[test]
fn a_shape_becomes_one_present_voice_at_its_pitch() {
    use cymatik::gui::visuals::render3d::scene::pitch_bin;
    let mut scene = Scene::default();
    scene.shapes.push(Shape::new(
        Primitive::Sphere,
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.4, 0.12, 0.12),
    ));
    let mut snap = StageSnapshot::default();
    scene.write_snapshot(&mut snap);
    assert!(snap.voices[0].present);
    // Pitch comes from the shape's height.
    let expected = bin_freq(pitch_bin(0.0));
    assert!((snap.voices[0].params.freq_hz - expected).abs() < 1e-3);
    assert!(!snap.voices[1].present);
}

#[test]
fn shape_x_extent_becomes_the_voice_time_span() {
    let mut scene = Scene::default();
    // A bar on the left half of the stage.
    scene.shapes.push(Shape::new(
        Primitive::Sphere,
        Vec3::new(-HALF_X * 0.5, 0.0, 0.0),
        Vec3::new(HALF_X * 0.25, 0.12, 0.12),
    ));
    let mut snap = StageSnapshot::default();
    scene.write_snapshot(&mut snap);
    let v = snap.voices[0];
    assert!(v.start < v.end && v.start >= 0.0 && v.end <= 1.0);
    // Left-of-center bar → span in the first half of the loop.
    assert!(v.end < 0.6, "span end {} not in the first half", v.end);
}

#[test]
fn a_higher_bar_lands_at_a_higher_pitch() {
    let mut low = Scene::default();
    low.shapes.push(Shape::new(
        Primitive::Sphere,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(0.3, 0.1, 0.1),
    ));
    let mut high = Scene::default();
    high.shapes.push(Shape::new(
        Primitive::Sphere,
        Vec3::new(0.0, 0.5, 0.0),
        Vec3::new(0.3, 0.1, 0.1),
    ));
    let (mut a, mut b) = (StageSnapshot::default(), StageSnapshot::default());
    low.write_snapshot(&mut a);
    high.write_snapshot(&mut b);
    assert!(b.voices[0].params.freq_hz > a.voices[0].params.freq_hz);
}

#[test]
fn handle_octahedron_matches_its_constant_and_radius() {
    let center = Vec3::new(0.3, -0.2, 0.1);
    let r = 0.06;
    let mut v = Vec::new();
    mesh::push_handle_octahedron(&mut v, center, r, [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(v.len(), mesh::HANDLE_VERTICES);
    assert_eq!(v.len() % 3, 0, "handle is not a triangle list");
    for vert in &v {
        // Every octahedron vertex is a tip: exactly `r` from the center, on
        // an axis; its normal is unit length.
        let d = Vec3::new(
            vert.pos[0] - center.x,
            vert.pos[1] - center.y,
            vert.pos[2] - center.z,
        );
        assert!((d.dot(d).sqrt() - r).abs() < 1e-6);
        let n = Vec3::new(vert.normal[0], vert.normal[1], vert.normal[2]);
        assert!((n.dot(n).sqrt() - 1.0).abs() < 1e-5);
    }
}

// --- Per-shape settings (Phase C2 / E) ---

#[test]
fn muted_shape_leaves_its_slot_absent() {
    let mut scene = Scene::default();
    scene.shapes.push(Shape::new(
        Primitive::Sphere,
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.4, 0.12, 0.12),
    ));
    let mut snap = StageSnapshot::default();
    scene.write_snapshot(&mut snap);
    assert!(snap.voices[0].present);
    scene.shapes[0].muted = true;
    scene.write_snapshot(&mut snap);
    assert!(!snap.voices[0].present, "muted shape must not sound");
}

#[test]
fn clear_removes_everything() {
    let mut scene = Scene::default();
    scene.add_bar(Primitive::Sphere);
    scene.add_bar(Primitive::Sphere);
    scene.clear();
    assert!(scene.shapes.is_empty());
    assert_eq!(scene.selected, None);
}

#[test]
fn duplicate_copies_the_selection_and_selects_the_copy() {
    let mut scene = Scene::default();
    scene.add_bar(Primitive::Sphere);
    scene.shapes[0].voice.master = 0.3;
    scene.duplicate_selected();
    assert_eq!(scene.shapes.len(), 2);
    assert_eq!(scene.selected, Some(1));
    // The copy carries the original's voice and lands inside the stage.
    assert!((scene.shapes[1].voice.master - 0.3).abs() < 1e-6);
    let c = scene.shapes[1].center;
    assert!(c.x.abs() <= HALF_X && c.y.abs() <= HALF_Y);
    // Nothing selected → no-op.
    scene.selected = None;
    scene.duplicate_selected();
    assert_eq!(scene.shapes.len(), 2);
}

// --- Form → sound (Phase E) ---

#[test]
fn a_new_shape_is_a_smooth_wavetable_voice() {
    let scene = {
        let mut s = Scene::default();
        s.add_bar(Primitive::Sphere);
        s
    };
    // Its tone is its form: the oscillator reads the generated wavetable.
    assert_eq!(scene.shapes[0].voice.waveform, Waveform::Wavetable);
    assert_eq!(scene.shapes[0].roughness, 0.0);
}

#[test]
fn roughness_reshapes_the_wave_and_flows_into_the_snapshot() {
    let mut shape = Shape::new(
        Primitive::Pyramid,
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.4, 0.1, 0.1),
    );
    let smooth = shape.voice.wavetable;
    shape.set_roughness(1.0);
    let rough = shape.voice.wavetable;
    // A jagged form makes a different (harmonically richer) wave.
    let diff = smooth
        .iter()
        .zip(&rough)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(diff > 0.1, "roughness changed nothing (max diff {diff})");

    let mut scene = Scene::default();
    scene.shapes.push(shape);
    let mut snap = StageSnapshot::default();
    scene.write_snapshot(&mut snap);
    assert_eq!(snap.voices[0].params.wavetable, rough);
}

#[test]
fn resizing_length_stretches_the_envelope_with_it() {
    let mut shape = Shape::new(
        Primitive::Sphere,
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.4, 0.1, 0.1),
    );
    shape.voice.adsr.attack = 0.1;
    shape.voice.adsr.decay = 0.2;
    shape.voice.adsr.release = 0.4;
    // Double the length → attack/decay/release double too (geometry ⇄ sound).
    shape.resize_length(0.8);
    assert!((shape.half.x - 0.8).abs() < 1e-5);
    assert!((shape.voice.adsr.attack - 0.2).abs() < 1e-5);
    assert!((shape.voice.adsr.decay - 0.4).abs() < 1e-5);
    assert!((shape.voice.adsr.release - 0.8).abs() < 1e-5);
    // Halving goes back down.
    shape.resize_length(0.4);
    assert!((shape.voice.adsr.attack - 0.1).abs() < 1e-5);
    // The sustain *level* is untouched by geometry.
    assert_eq!(
        shape.voice.adsr.sustain,
        Shape::new(
            Primitive::Sphere,
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.4, 0.1, 0.1)
        )
        .voice
        .adsr
        .sustain
    );
}

#[test]
fn resize_axis_carries_each_axis_coupling() {
    // One entry point for both resize paths (handles + ⌥-drag): X scales the
    // envelope, Y is purely visual, Z regenerates the wavetable's partials.
    let mut shape = Shape::new(
        Primitive::Pyramid,
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.4, 0.1, 0.1),
    );
    shape.voice.adsr.attack = 0.1;
    shape.resize_axis(0, 0.8);
    assert!((shape.half.x - 0.8).abs() < 1e-5);
    assert!((shape.voice.adsr.attack - 0.2).abs() < 1e-5, "X → envelope");

    shape.resize_axis(1, 0.5);
    assert!((shape.half.y - 0.5).abs() < 1e-5);

    let before = shape.voice.wavetable;
    let partials_before = shape.partials();
    shape.resize_axis(2, HALF_Z);
    assert!(shape.partials() > partials_before, "Z → more partials");
    assert!(shape.voice.wavetable != before, "Z → wavetable regenerated");

    // Clamps hold: a negative or oversized request stays inside the stage.
    shape.resize_axis(1, -1.0);
    assert!(shape.half.y >= 0.0);
    shape.resize_axis(0, 100.0);
    assert!(shape.half.x <= HALF_X);
}

// --- Sketch: play a note → a shape (Phase E) ---

#[test]
fn add_note_shape_places_at_the_notes_pitch() {
    use cymatik::dsp::config::STAGE_MIN_MIDI;
    use cymatik::gui::visuals::render3d::scene::pitch_bin;
    for semis in [0u8, 7, 12, 24, 47] {
        let mut scene = Scene::default();
        scene.add_note_shape(STAGE_MIN_MIDI + semis, 0.5);
        assert_eq!(scene.shapes.len(), 1);
        assert_eq!(pitch_bin(scene.shapes[0].center.y), semis as usize);
    }
}

#[test]
fn add_note_shape_maps_playhead_to_x_and_selects() {
    let mut scene = Scene::default();
    scene.add_note_shape(60, 0.0);
    let left = scene.shapes[0].center.x;
    scene.add_note_shape(60, 1.0);
    assert!(scene.shapes[1].center.x > left);
    assert_eq!(scene.selected, Some(1));
    // Out-of-range notes clamp to the stage's edge bins.
    let mut edge = Scene::default();
    edge.add_note_shape(200, 0.5);
    assert_eq!(
        cymatik::gui::visuals::render3d::scene::pitch_bin(edge.shapes[0].center.y),
        config::STAGE_PITCH_BINS - 1
    );
}

#[test]
fn depth_sets_the_partial_count_and_reshapes_the_wave() {
    use cymatik::dsp::form::MAX_FORM_PARTIALS;
    // A shallow shape is a single partial (pure); a deep one stacks several.
    let mut thin = Shape::new(
        Primitive::Pyramid,
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.4, 0.1, 0.02),
    );
    thin.set_roughness(1.0);
    let mut deep = Shape::new(
        Primitive::Pyramid,
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.4, 0.1, HALF_Z),
    );
    deep.set_roughness(1.0);
    assert_eq!(thin.partials(), 1);
    assert_eq!(deep.partials(), MAX_FORM_PARTIALS);
    // More partials → a different (richer) wave, even at the same roughness.
    let diff = thin
        .voice
        .wavetable
        .iter()
        .zip(&deep.voice.wavetable)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(
        diff > 0.1,
        "depth did not change the wave (max diff {diff})"
    );
}

#[test]
fn drive_brightens_the_form_partials() {
    use cymatik::dsp::form::{MAX_FORM_PARTIALS, filtered_partials};
    use cymatik::dsp::voice::VoiceParams;
    // Drive adds upper harmonics: the higher partials grow relative to the
    // fundamental when drive is applied (the form gets busier/brighter).
    let ratio = |drive: f32| {
        let v = VoiceParams {
            drive,
            cutoff_hz: 20_000.0,
            ..Default::default()
        };
        let a = filtered_partials(
            Primitive::Pyramid,
            0.2,
            MAX_FORM_PARTIALS,
            (&v).into(),
            220.0,
            48_000.0,
        );
        a[MAX_FORM_PARTIALS - 1] / a[0]
    };
    assert!(
        ratio(0.9) > ratio(0.0) * 1.3,
        "drive did not brighten the partials"
    );
}

// --- Displaced primitive shells (Phase F) ---

/// A saturated sculpt field: alternating full-out/full-in cells — the extreme
/// hand-crafted surface.
fn saturated_sculpt() -> SculptField {
    let mut field = SculptField::default();
    for (i, row) in field.cells.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = if (i + j) % 2 == 0 { 1.0 } else { -1.0 };
        }
    }
    field
}

/// A worst-case surface motion: amplitudes far past 1 (exercising the ripple
/// clamp), full drive, no breathing, a saturated sculpt.
fn worst_case_shell(primitive: Primitive, center: Vec3, half: Vec3) -> Vec<mesh::Vertex> {
    let amps = [5.0f32; 12];
    let hull = [1.0f32; 8];
    let sculpt = saturated_sculpt();
    let mut v = Vec::new();
    mesh::push_primitive_shell(
        &mut v,
        primitive,
        center,
        half,
        &mesh::SurfaceMotion {
            amps: &amps,
            count: amps.len(),
            hull: &hull,
            cycle_scale: 1.0,
            breath: 1.0,
            drive: 1.0,
            sculpt: &sculpt,
        },
        [1.0, 1.0, 1.0, 1.0],
    );
    v
}

#[test]
fn shell_mesh_stays_inside_the_box() {
    // Even under extreme ripples the shell must stay inside the AABB, so
    // picking and clamp_to_stage stay honest.
    let center = Vec3::new(0.3, -0.2, 0.1);
    let half = Vec3::new(0.5, 0.3, 0.4);
    for primitive in [Primitive::Sphere, Primitive::Box, Primitive::Pyramid] {
        for vert in worst_case_shell(primitive, center, half) {
            let [x, y, z] = vert.pos;
            assert!(
                (x - center.x).abs() <= half.x + 1e-4
                    && (y - center.y).abs() <= half.y + 1e-4
                    && (z - center.z).abs() <= half.z + 1e-4,
                "{primitive:?} shell vertex ({x}, {y}, {z}) escapes the box"
            );
        }
    }
}

#[test]
fn shell_mesh_is_an_even_line_list_matching_its_constant() {
    let center = Vec3::new(0.0, 0.0, 0.0);
    let half = Vec3::new(0.5, 0.3, 0.4);
    for (primitive, expected) in [
        (Primitive::Sphere, mesh::SPHERE_SHELL_VERTICES),
        (Primitive::Box, mesh::BOX_SHELL_VERTICES),
        (Primitive::Pyramid, mesh::PYRAMID_SHELL_VERTICES),
    ] {
        let v = worst_case_shell(primitive, center, half);
        assert_eq!(v.len() % 2, 0, "{primitive:?} shell is not a line list");
        assert_eq!(v.len(), expected, "{primitive:?} shell size drifted");
        assert!(v.len() <= mesh::SHELL_VERTICES_MAX);
    }
}

/// The worst-case motion as a solid mesh (same extremes as `worst_case_shell`).
fn worst_case_solid(primitive: Primitive, center: Vec3, half: Vec3) -> Vec<mesh::SolidVertex> {
    let amps = [5.0f32; 12];
    let hull = [1.0f32; 8];
    let sculpt = saturated_sculpt();
    let mut v = Vec::new();
    mesh::push_primitive_solid(
        &mut v,
        primitive,
        center,
        half,
        &mesh::SurfaceMotion {
            amps: &amps,
            count: amps.len(),
            hull: &hull,
            cycle_scale: 1.0,
            breath: 1.0,
            drive: 1.0,
            sculpt: &sculpt,
        },
        [1.0, 1.0, 1.0, 1.0],
    );
    v
}

#[test]
fn solid_mesh_stays_inside_the_box() {
    // The solid sits at an inset of the wire shell's displacement, so the
    // same containment must hold under the same extremes.
    let center = Vec3::new(0.3, -0.2, 0.1);
    let half = Vec3::new(0.5, 0.3, 0.4);
    for primitive in [Primitive::Sphere, Primitive::Box, Primitive::Pyramid] {
        for vert in worst_case_solid(primitive, center, half) {
            let [x, y, z] = vert.pos;
            assert!(
                (x - center.x).abs() <= half.x + 1e-4
                    && (y - center.y).abs() <= half.y + 1e-4
                    && (z - center.z).abs() <= half.z + 1e-4,
                "{primitive:?} solid vertex ({x}, {y}, {z}) escapes the box"
            );
        }
    }
}

#[test]
fn solid_mesh_is_a_triangle_list_matching_its_constant() {
    let center = Vec3::new(0.0, 0.0, 0.0);
    let half = Vec3::new(0.5, 0.3, 0.4);
    for (primitive, expected) in [
        (Primitive::Sphere, mesh::SPHERE_SOLID_VERTICES),
        (Primitive::Box, mesh::BOX_SOLID_VERTICES),
        (Primitive::Pyramid, mesh::PYRAMID_SOLID_VERTICES),
    ] {
        let v = worst_case_solid(primitive, center, half);
        assert_eq!(v.len() % 3, 0, "{primitive:?} solid is not a triangle list");
        assert_eq!(v.len(), expected, "{primitive:?} solid size drifted");
        assert!(v.len() <= mesh::SOLID_VERTICES_MAX);
    }
}

#[test]
fn solid_normals_are_unit_length_and_point_outward() {
    // On a plain rest sphere (no ripples, no sculpt) every normal must be
    // unit length and leave the shape — positive dot with the radial
    // direction from the center.
    let center = Vec3::new(0.2, -0.1, 0.3);
    let half = Vec3::new(0.5, 0.3, 0.4);
    let amps = [0.0f32; 12];
    let hull = [1.0f32; 8];
    let sculpt = SculptField::default();
    let mut v = Vec::new();
    mesh::push_primitive_solid(
        &mut v,
        Primitive::Sphere,
        center,
        half,
        &mesh::SurfaceMotion {
            amps: &amps,
            count: 1,
            hull: &hull,
            cycle_scale: 1.0,
            breath: 1.0,
            drive: 0.0,
            sculpt: &sculpt,
        },
        [1.0, 1.0, 1.0, 1.0],
    );
    for vert in &v {
        let n = Vec3::new(vert.normal[0], vert.normal[1], vert.normal[2]);
        assert!((n.dot(n).sqrt() - 1.0).abs() < 1e-4, "normal not unit");
        let radial = Vec3::new(
            vert.pos[0] - center.x,
            vert.pos[1] - center.y,
            vert.pos[2] - center.z,
        );
        if radial.dot(radial).sqrt() > 1e-3 {
            assert!(n.dot(radial) > 0.0, "normal points into the sphere");
        }
    }
}

#[test]
fn closing_the_filter_smooths_the_shell() {
    use cymatik::dsp::filter::FilterType;
    use cymatik::dsp::form::{MAX_FORM_PARTIALS, filtered_partials};
    use cymatik::dsp::voice::VoiceParams;
    let center = Vec3::new(0.0, 0.0, 0.0);
    let half = Vec3::new(0.5, 0.3, 0.4);
    let hull = [1.0f32; 8];
    // The shell's max deviation from its rest surface, at a given cutoff.
    let deviation = |cutoff_hz: f32| {
        let v = VoiceParams {
            filter_type: FilterType::Low,
            cutoff_hz,
            ..Default::default()
        };
        let amps = filtered_partials(
            Primitive::Pyramid,
            1.0,
            MAX_FORM_PARTIALS,
            (&v).into(),
            220.0,
            48_000.0,
        );
        let motion = |amps: &[f32]| {
            let mut out = Vec::new();
            mesh::push_primitive_shell(
                &mut out,
                Primitive::Pyramid,
                center,
                half,
                &mesh::SurfaceMotion {
                    amps,
                    count: MAX_FORM_PARTIALS,
                    hull: &hull,
                    cycle_scale: 1.0,
                    breath: 1.0,
                    drive: 0.0,
                    sculpt: &SculptField::default(),
                },
                [1.0; 4],
            );
            out
        };
        let rest = motion(&[0.0; MAX_FORM_PARTIALS]);
        motion(&amps)
            .iter()
            .zip(&rest)
            .map(|(a, b)| {
                (a.pos[0] - b.pos[0])
                    .abs()
                    .max((a.pos[1] - b.pos[1]).abs())
                    .max((a.pos[2] - b.pos[2]).abs())
            })
            .fold(0.0f32, f32::max)
    };
    // A filter closed well below the fundamental flattens the ripples; an
    // open one leaves them large.
    assert!(
        deviation(18_000.0) > deviation(60.0) * 3.0,
        "closing the filter did not smooth the shell"
    );
}

#[test]
fn add_bar_sets_the_primitive_and_its_wavetable() {
    use cymatik::dsp::form::wavetable_from_form;
    let mut scene = Scene::default();
    scene.add_bar(Primitive::Box);
    let shape = &scene.shapes[0];
    assert_eq!(shape.primitive, Primitive::Box);
    assert_eq!(
        shape.voice.wavetable,
        wavetable_from_form(
            Primitive::Box,
            shape.roughness,
            shape.partials(),
            &shape.sculpt
        )
    );
}

#[test]
fn refresh_wave_restores_the_form_after_a_voice_reset() {
    use cymatik::dsp::form::wavetable_from_form;
    use cymatik::dsp::voice::VoiceParams;
    // The panel's "Reset controls" wipes the voice (waveform back to sine);
    // refresh_wave must rebuild the form's wavetable so look and sound agree.
    let mut shape = Shape::new(
        Primitive::Box,
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.4, 0.1, 0.1),
    );
    shape.set_roughness(0.8);
    shape.voice = VoiceParams::default();
    shape.refresh_wave();
    assert_eq!(shape.voice.waveform, Waveform::Wavetable);
    assert_eq!(
        shape.voice.wavetable,
        wavetable_from_form(Primitive::Box, 0.8, shape.partials(), &shape.sculpt)
    );
}

// --- Sculpt (Phase G) ---

#[test]
fn dab_is_local_and_wraps_in_t() {
    use cymatik::dsp::form::{SCULPT_T, SCULPT_U};
    let mut field = SculptField::default();
    field.dab(0.5, 0.02, 1.0);
    // The perimeter wraps: a dab near t = 0 reaches the cell near t = 1.
    let wrapped = field.cells[SCULPT_U / 2][SCULPT_T - 1];
    assert!(
        wrapped > 0.01,
        "dab did not wrap around the perimeter ({wrapped})"
    );
    // …but stays local along the length: cells far in u are untouched.
    for row in &field.cells[0..3] {
        for &c in row {
            assert!(c.abs() < 1e-4, "dab leaked far along the length ({c})");
        }
    }
}

#[test]
fn sculpt_reshapes_the_wave_and_flows_into_the_snapshot() {
    let mut scene = Scene::default();
    scene.add_bar(Primitive::Sphere);
    let flat_wave = scene.shapes[0].voice.wavetable;
    {
        let shape = scene.selected_mut().unwrap();
        // Two saturated bumps along the length — strong low-harmonic content.
        for _ in 0..5 {
            shape.sculpt.dab(0.25, 0.1, 1.0);
            shape.sculpt.dab(0.75, 0.1, 1.0);
        }
        shape.refresh_wave();
    }
    let sculpted_wave = scene.shapes[0].voice.wavetable;
    let diff = flat_wave
        .iter()
        .zip(&sculpted_wave)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(diff > 0.05, "sculpting changed nothing (max diff {diff})");

    let mut snap = StageSnapshot::default();
    scene.write_snapshot(&mut snap);
    assert_eq!(snap.voices[0].params.wavetable, sculpted_wave);
}

#[test]
fn smooth_relaxes_to_flat() {
    use cymatik::dsp::form::SCULPT_RELAX;
    let mut field = saturated_sculpt();
    assert!(!field.is_flat());
    for _ in 0..12 {
        field.relax(SCULPT_RELAX);
    }
    assert!(field.is_flat(), "repeated smoothing never reached flat");
}

#[test]
fn duplicate_carries_the_sculpt() {
    let mut scene = Scene::default();
    scene.add_bar(Primitive::Sphere);
    scene.selected_mut().unwrap().sculpt.dab(0.3, 0.6, 0.8);
    scene.selected_mut().unwrap().refresh_wave();
    scene.duplicate_selected();
    assert_eq!(scene.shapes[1].sculpt, scene.shapes[0].sculpt);
    assert_eq!(
        scene.shapes[1].voice.wavetable,
        scene.shapes[0].voice.wavetable
    );
}

#[test]
fn nearest_surface_anchor_finds_the_grabbed_point() {
    // A probe far along +Y must anchor to the sphere's top equator point:
    // u = 0.5 (mid-length), t = 0 (the +Y side), with an outward (+Y) normal.
    let center = Vec3::new(0.0, 0.0, 0.0);
    let half = Vec3::new(0.5, 0.3, 0.4);
    let anchor =
        mesh::nearest_surface_anchor(Primitive::Sphere, center, half, Vec3::new(0.0, 10.0, 0.0));
    assert!((anchor.u - 0.5).abs() < 0.05, "u = {}", anchor.u);
    assert!(anchor.t < 0.05 || anchor.t > 0.95, "t = {}", anchor.t);
    assert!(
        anchor.normal.y > 0.9,
        "normal not outward: {:?}",
        anchor.normal
    );
    // The anchor point sits on the rest surface, inside the box.
    assert!(anchor.point.y > 0.0 && anchor.point.y <= half.y);
}

// --- Angular ripple lobes (Phase I) ---

#[test]
fn ripples_lobe_around_the_cross_section() {
    // A single partial no longer displaces a whole cross-section uniformly:
    // its cos(k·θ) lobes leave some perimeter positions at rest while others
    // swing fully — so vertices sharing a length station differ.
    let center = Vec3::new(0.0, 0.0, 0.0);
    let half = Vec3::new(0.5, 0.3, 0.4);
    let hull = [1.0f32; 8];
    let sculpt = SculptField::default();
    let build = |amps: &[f32; 12]| {
        let mut out = Vec::new();
        mesh::push_primitive_shell(
            &mut out,
            Primitive::Box,
            center,
            half,
            &mesh::SurfaceMotion {
                amps,
                count: 1,
                hull: &hull,
                cycle_scale: 1.0,
                breath: 1.0,
                drive: 0.0,
                sculpt: &sculpt,
            },
            [1.0; 4],
        );
        out
    };
    let rest = build(&[0.0; 12]);
    let rippled = build(&{
        let mut amps = [0.0; 12];
        amps[0] = 1.0;
        amps
    });

    // Group per-vertex deviations by their rest length station (x).
    let mut groups: std::collections::BTreeMap<i32, Vec<f32>> = std::collections::BTreeMap::new();
    for (a, b) in rippled.iter().zip(&rest) {
        let dev = ((a.pos[0] - b.pos[0]).powi(2)
            + (a.pos[1] - b.pos[1]).powi(2)
            + (a.pos[2] - b.pos[2]).powi(2))
        .sqrt();
        groups
            .entry((b.pos[0] * 1000.0).round() as i32)
            .or_default()
            .push(dev);
    }
    // Some station must hold both a near-rest vertex (a lobe's node) and a
    // strongly displaced one (its antinode) — impossible with the old
    // uniform-around-the-ring ripple.
    let lobed = groups.values().any(|devs| {
        let max = devs.iter().cloned().fold(0.0f32, f32::max);
        let min = devs.iter().cloned().fold(f32::INFINITY, f32::min);
        max > 0.02 && min < 0.1 * max
    });
    assert!(lobed, "no station shows both a lobe node and an antinode");
}

#[test]
fn sphere_poles_stay_pinned_under_lobes() {
    // The angular lobes taper with the cross-section radius, so the pole
    // vertices of every longitude line coincide instead of fanning apart.
    let center = Vec3::new(0.0, 0.0, 0.0);
    let half = Vec3::new(0.5, 0.3, 0.4);
    let v = worst_case_shell(Primitive::Sphere, center, half);
    // Longitude lines come first: SPHERE_LONGS polylines of SHELL_U segments
    // (2·SHELL_U vertices each); each starts at the −X pole.
    let line_len = 2 * 96;
    let first_pole = v[0].pos;
    for l in 1..16 {
        let pole = v[l * line_len].pos;
        for (a, b) in pole.iter().zip(&first_pole) {
            assert!((a - b).abs() < 1e-4, "pole vertices fan apart");
        }
    }
}
