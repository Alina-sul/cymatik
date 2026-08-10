//! The 3D stage viewport: raw wgpu/WGSL rendered inside the egui pass via
//! `egui_wgpu::CallbackTrait`, with a hand-written orbit camera and placeable
//! shapes drawn as lit solid shells with wire ripple detail (depth-tested —
//! the pass carries the depth attachment `NativeOptions::depth_buffer` asks
//! for).
//!
//! Input routing: drag on a shape moves it (in the time/pitch plane, or the
//! floor plane with ⇧ held); dragging one of the selected shape's handles (or
//! ⌥-dragging) resizes; ⌘-drag sculpts; drag on empty space orbits; scroll
//! zooms; a click selects. The toolbar above the canvas adds and deletes
//! shapes.
//!
//! GPU resources (pipelines + buffers) are created once at startup and stored
//! in egui-wgpu's `callback_resources`; per frame the callback writes one
//! small uniform plus the solid and line vertex lists. The audio thread is
//! never involved.

pub mod camera;
pub mod mesh;
pub mod scene;

use crate::colormap::ColorMap;
use crate::dsp::form::{Primitive, ToneShaping, envelope_hull, filtered_partials, lfo_sample};
use crate::dsp::lfo::LfoTarget;
use crate::dsp::stage::bin_freq;
use crate::params::StageControl;
use bytemuck::{Pod, Zeroable};
use camera::{OrbitCamera, Ray, Vec3};
use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Rgba, Sense, Vec2};
use eframe::egui_wgpu::{self, wgpu};
use scene::Scene;

/// The per-frame shader uniforms: the camera matrix (colors are per-vertex).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    mvp: [[f32; 4]; 4],
}

/// Brightness passed to the color map for every bar (full swatch lightness —
/// selection is marked by brightening the solid, not by dimming the rest).
const SHAPE_BRIGHTNESS: f32 = 1.0;
/// Contour alpha for a muted shape — faint, so it reads as present but silent.
const MUTED_ALPHA: f32 = 0.3;
/// Alpha of the wire shell drawn over a shape's solid — surface detail, not
/// the body itself.
const WIRE_DETAIL_ALPHA: f32 = 0.35;
/// How much brighter the selected shape's solid draws (rgb multiplier).
const SELECTED_BRIGHTEN: f32 = 1.25;
/// Sculpt brush strength per screen point of drag along the surface normal.
const SCULPT_SENSITIVITY: f32 = 0.01;
/// The depth format the stage pipelines expect. Must stay in sync with
/// `NativeOptions::depth_buffer = 24` in `gui::run` — egui-wgpu maps 24 bits
/// to this format and doesn't expose it back at runtime.
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
/// Radius of a resize handle's octahedron (world units).
const HANDLE_R: f32 = 0.06;
/// Gap between a shape's AABB face and its resize handle.
const HANDLE_OFFSET: f32 = 0.10;
/// Extra pick slop around a handle (multiplies [`HANDLE_R`]).
const HANDLE_PICK_SLOP: f32 = 1.8;

/// An in-progress drag on a shape: a move/resize in a plane, a sculpt stroke
/// on the surface (⌘), or a stretch of one axis by its resize handle.
enum Drag {
    Move(DragMove),
    Sculpt(DragSculpt),
    Handle(DragHandle),
}

/// An in-progress shape drag: which shape, the plane it acts in (`axis =
/// value`), and whether it's a resize (⌥) rather than a move.
///
/// `offset` keeps the drag relative so the shape doesn't jump to the pointer:
/// for a **move** it is `center − grab` (added to the pointer → the center);
/// for a **resize** it is `half − |grab − center|` per axis (added to the
/// pointer's distance from `center` → the new half-extent). `center` is the
/// shape's center at drag start, held fixed while resizing.
struct DragMove {
    index: usize,
    axis: usize,
    value: f32,
    offset: Vec3,
    center: Vec3,
    resize: bool,
}

/// An in-progress sculpt stroke (⌘-drag): the grabbed chart point, fixed for
/// the whole stroke (grab-and-pull, not paint), and the surface normal's
/// on-screen direction — dragging along it pulls the clay out, against it
/// pushes in.
struct DragSculpt {
    index: usize,
    u: f32,
    t: f32,
    screen_dir: Vec2,
}

/// An in-progress handle drag: which shape and which axis the grabbed handle
/// stretches. The new half-extent tracks the pointer's closest point on that
/// axis (minus the handle's standoff, so nothing jumps at grab).
struct DragHandle {
    index: usize,
    axis: usize,
}

/// The six resize-handle positions for a shape: one per AABB face, standing
/// [`HANDLE_OFFSET`] off it, tagged with the axis each stretches.
fn handle_centers(shape: &scene::Shape) -> [(usize, Vec3); 6] {
    let c = shape.center;
    let h = shape.half;
    [
        (0, Vec3::new(c.x + h.x + HANDLE_OFFSET, c.y, c.z)),
        (0, Vec3::new(c.x - h.x - HANDLE_OFFSET, c.y, c.z)),
        (1, Vec3::new(c.x, c.y + h.y + HANDLE_OFFSET, c.z)),
        (1, Vec3::new(c.x, c.y - h.y - HANDLE_OFFSET, c.z)),
        (2, Vec3::new(c.x, c.y, c.z + h.z + HANDLE_OFFSET)),
        (2, Vec3::new(c.x, c.y, c.z - h.z - HANDLE_OFFSET)),
    ]
}

/// The axis of the handle `ray` hits on `shape`, if any (nearest hit wins).
fn pick_handle(shape: &scene::Shape, ray: &Ray) -> Option<usize> {
    let slop = Vec3::new(
        HANDLE_R * HANDLE_PICK_SLOP,
        HANDLE_R * HANDLE_PICK_SLOP,
        HANDLE_R * HANDLE_PICK_SLOP,
    );
    handle_centers(shape)
        .iter()
        .filter_map(|&(axis, pos)| ray.hit_box(pos, slop).map(|t| (axis, t)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(axis, _)| axis)
}

/// GUI-side viewport state: the orbit camera, the placed shapes, and whether
/// the wgpu resources exist (false under the glow fallback renderer).
#[derive(Default)]
pub struct StageView {
    pub camera: OrbitCamera,
    pub scene: Scene,
    /// The audio thread's loop position in `[0, 1)`, drawn as the sweep plane.
    pub playhead: f32,
    /// Sketch mode: while on, playing a note drops a shape at that pitch.
    pub sketch: bool,
    /// Wall-clock time (s) at the previous frame, for the LFO `dt`.
    last_time: f32,
    /// The shape drag in progress, if any (`None` while orbiting).
    drag: Option<Drag>,
    /// The resize-handle axis under the pointer this frame (drawn brighter).
    hover_handle: Option<usize>,
    available: bool,
}

impl StageView {
    /// Marks the wgpu resources as ready (called from `init` via the app).
    pub fn set_available(&mut self, on: bool) {
        self.available = on;
    }
}

/// Creates the stage's GPU resources and stores them in egui-wgpu's
/// `callback_resources`. Returns whether the wgpu renderer is active.
pub fn init(cc: &eframe::CreationContext<'_>) -> bool {
    let Some(render_state) = cc.wgpu_render_state.as_ref() else {
        return false;
    };
    let resources = StageResources::new(&render_state.device, render_state.target_format);
    render_state
        .renderer
        .write()
        .callback_resources
        .insert(resources);
    true
}

/// Fills the available area with the stage: the toolbar row, then the canvas
/// with the wireframe box, the placed shapes (tinted by their pitch via the
/// color map), the sweeping playhead, and orbit/move/select input.
pub fn viewport(
    ui: &mut egui::Ui,
    view: &mut StageView,
    ctl: &mut StageControl,
    colormap: &ColorMap,
    accent: Color32,
    sample_rate: f32,
) {
    if !view.available {
        super::placeholder(
            ui,
            ui.available_height(),
            "3D — stage",
            "wgpu renderer unavailable",
        );
        return;
    }

    toolbar(ui, &mut view.scene, ctl, &mut view.sketch);

    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), ui.available_height()),
        Sense::click_and_drag(),
    );
    let aspect = rect.width() / rect.height().max(1.0);

    handle_input(ui, view, &response, rect, aspect);

    // Backing panel matching the 2D scope, then the 3D lines on top.
    ui.painter_at(rect)
        .rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);

    // Advance each shape's LFO phase by rate·dt (continuous across rate
    // changes) so the forms animate; the app repaints every frame already.
    // `dt` is clamped so a paused/backgrounded frame can't jump the phase.
    let time = ui.input(|i| i.time) as f32;
    let dt = (time - view.last_time).clamp(0.0, 0.1);
    view.last_time = time;
    for s in view.scene.shapes.iter_mut() {
        if s.voice.lfo_target != LfoTarget::Off {
            s.lfo_phase += s.voice.lfo_rate * dt;
        }
    }

    // Rebuild both vertex lists: the line list (frame + grid in the accent,
    // each shape's wire shell as ripple detail, the playhead) and the solid
    // list (each unmuted shape's lit shell — the selected one brighter — plus
    // its resize handles).
    let accent_rgb = linear_rgb(accent);
    let mut vertices = Vec::with_capacity(VERTEX_CAPACITY);
    let mut solids = Vec::with_capacity(SOLID_VERTEX_CAPACITY);
    mesh::push_stage_lines(&mut vertices, accent_rgb);
    for (i, s) in view.scene.shapes.iter().enumerate() {
        let freq = bin_freq(scene::pitch_bin(s.center.y));
        let rgb = colormap.color_for_freq(freq, SHAPE_BRIGHTNESS).to_u8();
        let c = linear_rgb(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
        // The form IS the shape's voice: the primitive's shell rippled by its
        // partials, each at its filtered amplitude, sharpened by drive, shaped
        // by the envelope hull. The LFO animates the form the way it modulates
        // the sound — amp = the whole form breathes/dips (tremolo), pitch =
        // the ripples stretch, filter = the upper ripples swell.
        let selected = view.scene.selected == Some(i);
        let partials = s.partials();
        // One shared definition of what the LFO does, so the form animates by
        // exactly what the voice is modulated by (`LfoTarget::modulation`).
        let m = s
            .voice
            .lfo_target
            .modulation(lfo_sample(&s.voice, s.lfo_phase), s.voice.lfo_depth);
        let tone = ToneShaping {
            cutoff_hz: s.voice.cutoff_hz * m.cutoff_ratio,
            ..ToneShaping::from(&s.voice)
        };
        let amps = filtered_partials(s.primitive, s.roughness, partials, tone, freq, sample_rate);
        // Literal loop time: the note's real duration is its X-span fraction
        // of the loop, so the hull draws the envelope at true seconds.
        let note_secs = s.half.x / mesh::HALF_X * ctl.loop_secs;
        let hull = envelope_hull(&s.voice, note_secs);
        let motion = mesh::SurfaceMotion {
            amps: &amps,
            count: partials,
            hull: &hull,
            cycle_scale: m.pitch_ratio,
            breath: m.amp_scale,
            drive: s.voice.drive,
            sculpt: &s.sculpt,
        };
        if s.muted {
            // Muted = a hollow ghost: the wire shell alone, faint.
            mesh::push_primitive_shell(
                &mut vertices,
                s.primitive,
                s.center,
                s.half,
                &motion,
                [c[0], c[1], c[2], MUTED_ALPHA],
            );
        } else {
            // The solid body (brighter when selected), then its wire shell
            // drawn faintly on top as the ripple detail.
            let lift = if selected { SELECTED_BRIGHTEN } else { 1.0 };
            let body = [
                (c[0] * lift).min(1.0),
                (c[1] * lift).min(1.0),
                (c[2] * lift).min(1.0),
                1.0,
            ];
            mesh::push_primitive_solid(&mut solids, s.primitive, s.center, s.half, &motion, body);
            mesh::push_primitive_shell(
                &mut vertices,
                s.primitive,
                s.center,
                s.half,
                &motion,
                [c[0], c[1], c[2], WIRE_DETAIL_ALPHA],
            );
        }
        if selected {
            // The AABB outline is the resize bounds — shown while ⌥ (the
            // resize modifier) is held or a handle is being dragged, so the
            // eye sees clay, not a cage.
            let handle_drag = matches!(view.drag, Some(Drag::Handle(_)));
            if handle_drag || ui.input(|inp| inp.modifiers.alt) {
                mesh::push_box_lines(&mut vertices, s.center, s.half, [c[0], c[1], c[2], 0.35]);
            }
            // The resize handles: one per face, the hovered/dragged axis
            // brighter.
            let active_axis = match view.drag {
                Some(Drag::Handle(ref h)) => Some(h.axis),
                _ => view.hover_handle,
            };
            for (axis, pos) in handle_centers(s) {
                let lift = if active_axis == Some(axis) { 1.4 } else { 1.0 };
                let hc = [
                    (accent_rgb[0] * lift).min(1.0),
                    (accent_rgb[1] * lift).min(1.0),
                    (accent_rgb[2] * lift).min(1.0),
                    1.0,
                ];
                mesh::push_handle_octahedron(&mut solids, pos, HANDLE_R, hc);
            }
        }
    }
    mesh::push_playhead_lines(&mut vertices, view.playhead, accent_rgb);
    // The buffers are allocated at their capacities once; an oversized
    // write_buffer would panic in wgpu, so guard the invariant here.
    debug_assert!(vertices.len() <= VERTEX_CAPACITY);
    debug_assert!(solids.len() <= SOLID_VERTEX_CAPACITY);
    vertices.truncate(VERTEX_CAPACITY);
    solids.truncate(SOLID_VERTEX_CAPACITY);

    let uniforms = Uniforms {
        mvp: view.camera.view_proj(aspect).cols,
    };
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(
        rect,
        StageCallback {
            uniforms,
            vertices,
            solids,
        },
    ));
}

/// Converts an egui sRGB color to the linear RGB the shader writes (the
/// surface format re-encodes on output).
fn linear_rgb(c: Color32) -> [f32; 3] {
    let l = Rgba::from(c);
    [l.r(), l.g(), l.b()]
}

/// The on-screen (points, y-down) unit direction a world-space `dir` at
/// `origin` appears to point — used so a sculpt drag along the surface
/// normal's visible direction pulls the clay out. Falls back to "up = out"
/// when the normal points at the camera (no visible direction).
fn screen_direction(cam: &OrbitCamera, aspect: f32, rect: Rect, origin: Vec3, dir: Vec3) -> Vec2 {
    let vp = cam.view_proj(aspect);
    let project = |p: Vec3| -> Vec2 {
        let clip = vp.transform_point(p);
        let w = clip[3].max(1e-6);
        // NDC → screen points (y flipped: screen y grows downward).
        Vec2::new(
            clip[0] / w * rect.width() * 0.5,
            -clip[1] / w * rect.height() * 0.5,
        )
    };
    let tip = Vec3::new(
        origin.x + dir.x * 0.1,
        origin.y + dir.y * 0.1,
        origin.z + dir.z * 0.1,
    );
    let d = project(tip) - project(origin);
    if d.length() < 2.0 {
        Vec2::new(0.0, -1.0)
    } else {
        d.normalized()
    }
}

/// The rows above the canvas: a global row (add / clear / loop / level) and,
/// when a shape is selected, a per-shape row (size / volume / mute / duplicate
/// / delete).
fn toolbar(ui: &mut egui::Ui, scene: &mut Scene, ctl: &mut StageControl, sketch: &mut bool) {
    use crate::dsp::config;

    ui.horizontal(|ui| {
        let at_cap = scene.shapes.len() >= scene::MAX_SHAPES;
        // The palette: each primitive is a base timbre family.
        for (label, primitive, hint) in [
            ("+ ● orb", Primitive::Sphere, "pure, round tone"),
            ("+ ■ box", Primitive::Box, "hollow — odd harmonics"),
            ("+ ▲ pyramid", Primitive::Pyramid, "bright — all harmonics"),
        ] {
            if ui
                .add_enabled(!at_cap, egui::Button::new(label))
                .on_hover_text(hint)
                .clicked()
            {
                scene.add_bar(primitive);
            }
        }
        if ui
            .add_enabled(!scene.shapes.is_empty(), egui::Button::new("clear"))
            .on_hover_text("remove every shape")
            .clicked()
        {
            scene.clear();
        }
        // Sketch: play the keyboard to drop shapes at their pitch.
        if ui
            .selectable_label(*sketch, "✎ sketch")
            .on_hover_text("play notes to place them as shapes on the stage")
            .clicked()
        {
            *sketch = !*sketch;
        }

        ui.separator();
        ui.label("loop");
        ui.add(
            egui::DragValue::new(&mut ctl.loop_secs)
                .speed(0.05)
                .range(config::STAGE_LOOP_MIN_S..=config::STAGE_LOOP_MAX_S)
                .suffix(" s")
                .max_decimals(2),
        )
        .on_hover_text("seconds per playhead sweep");
        ui.label("level");
        ui.add(
            egui::DragValue::new(&mut ctl.level)
                .speed(0.01)
                .range(config::LEVEL_MIN..=config::LEVEL_MAX)
                .max_decimals(2),
        )
        .on_hover_text("stage output level");
    });

    // Per-shape row: shown only with a selection. Size lives in the right
    // panel ("Shape · size"), synced with ⌥-drag. Button intents are collected
    // while the shape is borrowed, then applied after the borrow ends.
    let (mut duplicate, mut delete) = (false, false);
    if let Some(shape) = scene.selected_mut() {
        ui.horizontal(|ui| {
            if ui
                .selectable_label(shape.muted, "mute")
                .on_hover_text("mute this shape")
                .clicked()
            {
                shape.muted = !shape.muted;
            }
            duplicate = ui.button("duplicate").clicked();
            delete = ui.button("delete").clicked();
            ui.weak("drag ● = resize (or ⌥drag) · ⌘drag = sculpt · sound: right panel");
        });
    } else {
        ui.weak("drag = move (⇧ floor) · drag ● = resize · ⌘drag = sculpt · space = orbit");
    }
    if duplicate {
        scene.duplicate_selected();
    }
    if delete {
        scene.delete_selected();
    }
}

/// Applies pointer input: click selects, drag on a shape moves it in a plane,
/// drag on empty space orbits, scroll zooms.
fn handle_input(
    ui: &egui::Ui,
    view: &mut StageView,
    response: &egui::Response,
    rect: Rect,
    aspect: f32,
) {
    // Copy of the camera so the closure doesn't hold a borrow of `view`
    // (orbit/zoom below mutate it; picking uses this frame's camera anyway).
    let cam = view.camera;
    let ray_at = move |pos: Pos2| -> Ray {
        // Screen position → NDC (y flipped: screen y grows downward).
        let ndc_x = (pos.x - rect.center().x) / (rect.width() * 0.5);
        let ndc_y = (rect.center().y - pos.y) / (rect.height() * 0.5);
        cam.pick_ray(ndc_x, ndc_y, aspect)
    };

    if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        view.scene.selected = view.scene.pick(&ray_at(pos));
    }

    if response.drag_started()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let ray = ray_at(pos);
        let (shift, alt, command) =
            ui.input(|i| (i.modifiers.shift, i.modifiers.alt, i.modifiers.command));
        // The selected shape's resize handles get first grab at the pointer —
        // they sit outside the shape's box, so this never shadows a shape.
        let on_handle = view.scene.selected.and_then(|index| {
            pick_handle(&view.scene.shapes[index], &ray)
                .map(|axis| Drag::Handle(DragHandle { index, axis }))
        });
        view.drag = on_handle.or_else(|| {
            view.scene.pick(&ray).and_then(|index| {
                view.scene.selected = Some(index);
                let s = view.scene.shapes[index];
                // ⌘ = sculpt the surface (wins over the other modifiers).
                if command {
                    let hit = ray.hit_box(s.center, s.half)?;
                    let anchor =
                        mesh::nearest_surface_anchor(s.primitive, s.center, s.half, ray.at(hit));
                    return Some(Drag::Sculpt(DragSculpt {
                        index,
                        u: anchor.u,
                        t: anchor.t,
                        screen_dir: screen_direction(
                            &cam,
                            aspect,
                            rect,
                            anchor.point,
                            anchor.normal,
                        ),
                    }));
                }
                // ⇧ = the floor plane (time × depth); plain = the "wall" (time ×
                // pitch). ⌥ makes the drag resize instead of move. So: ⌥ resizes
                // length + pitch-span; ⇧⌥ resizes length + depth (partials).
                let axis = if shift { 1 } else { 2 };
                let value = if axis == 1 { s.center.y } else { s.center.z };
                ray.hit_axis_plane(axis, value).map(|grab| {
                    // Keep the drag relative to where the shape was grabbed so it
                    // doesn't jump: for resize, offset = half − |grab − center| on
                    // the plane's second axis (depth on the floor, pitch on wall).
                    let offset = if alt {
                        let ox = s.half.x - (grab.x - s.center.x).abs();
                        if axis == 1 {
                            Vec3::new(ox, 0.0, s.half.z - (grab.z - s.center.z).abs())
                        } else {
                            Vec3::new(ox, s.half.y - (grab.y - s.center.y).abs(), 0.0)
                        }
                    } else {
                        s.center - grab
                    };
                    Drag::Move(DragMove {
                        index,
                        axis,
                        value,
                        offset,
                        center: s.center,
                        resize: alt,
                    })
                })
            })
        });
    }

    if response.dragged() {
        match &view.drag {
            Some(Drag::Sculpt(stroke)) => {
                // Pull/push the clay: the pointer's motion along the surface
                // normal's on-screen direction sets the dab's sign + strength.
                let gain = SCULPT_SENSITIVITY * response.drag_delta().dot(stroke.screen_dir);
                if gain != 0.0
                    && let Some(shape) = view.scene.shapes.get_mut(stroke.index)
                {
                    shape.sculpt.dab(stroke.u, stroke.t, gain);
                    shape.refresh_wave(); // the crafted bumps are audible live
                }
                ui.output_mut(|o| o.cursor_icon = CursorIcon::Grabbing);
            }
            Some(Drag::Handle(h)) => {
                // Stretch one axis: the half-extent tracks the pointer's
                // closest point on the axis line through the center, minus the
                // handle's standoff so nothing jumps at grab.
                if let Some(pos) = response.interact_pointer_pos()
                    && let Some(shape) = view.scene.shapes.get_mut(h.index)
                {
                    let s = ray_at(pos).closest_axis_param(shape.center, h.axis);
                    shape.resize_axis(h.axis, s.abs() - HANDLE_OFFSET);
                }
                ui.output_mut(|o| o.cursor_icon = CursorIcon::Grabbing);
            }
            Some(Drag::Move(drag)) => {
                if let Some(pos) = response.interact_pointer_pos()
                    && let Some(p) = ray_at(pos).hit_axis_plane(drag.axis, drag.value)
                    && let Some(shape) = view.scene.shapes.get_mut(drag.index)
                {
                    if drag.resize {
                        // ⌥-resize: half-extents track the pointer's distance
                        // from the fixed center, plus the grab offset (no jump).
                        // X always sets the length (which stretches the
                        // envelope); the plane's second axis sets pitch-span
                        // (wall) or depth → partials (floor).
                        shape.center = drag.center;
                        shape.resize_axis(0, (p.x - drag.center.x).abs() + drag.offset.x);
                        if drag.axis == 1 {
                            shape.resize_axis(2, (p.z - drag.center.z).abs() + drag.offset.z);
                        } else {
                            shape.resize_axis(1, (p.y - drag.center.y).abs() + drag.offset.y);
                        }
                    } else {
                        // Move in the plane only: the normal axis stays put.
                        let target = p + drag.offset;
                        if drag.axis == 1 {
                            shape.center.x = target.x;
                            shape.center.z = target.z;
                        } else {
                            shape.center.x = target.x;
                            shape.center.y = target.y;
                        }
                    }
                    shape.clamp_to_stage();
                }
            }
            None => {
                let d = response.drag_delta();
                view.camera.orbit(d.x, d.y);
            }
        }
    }
    if response.drag_stopped() {
        view.drag = None;
    }

    view.hover_handle = None;
    if response.hovered() {
        // Read, not consumed: if this viewport ever moves inside a
        // `ScrollArea`, the scroll will drive both it and the zoom.
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            view.camera.zoom(-scroll);
        }
        // Hint that shapes (and the selected shape's handles) are grabbable.
        if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
            let ray = ray_at(pos);
            view.hover_handle = view
                .scene
                .selected
                .and_then(|i| pick_handle(&view.scene.shapes[i], &ray));
            if view.hover_handle.is_some() || view.scene.pick(&ray).is_some() {
                ui.output_mut(|o| o.cursor_icon = CursorIcon::Grab);
            }
        }
    }
}

/// The long-lived GPU objects, created once and kept in `callback_resources`.
struct StageResources {
    /// The line pipeline (depth-tested, no depth writes).
    pipeline: wgpu::RenderPipeline,
    /// The solid pipeline (depth-tested *and* -written; drawn first).
    solid_pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform_buf: wgpu::Buffer,
    /// The whole line list (frame + shapes + playhead), rewritten each frame.
    vertex_buf: wgpu::Buffer,
    /// The solid list (shape bodies + resize handles), rewritten each frame.
    solid_vertex_buf: wgpu::Buffer,
}

/// Vertex capacity of `vertex_buf`: the stage frame, every shape's wire
/// shell (sized for the largest primitive), the selected shape's AABB outline
/// (24 vertices), and the playhead plane's outline.
const VERTEX_CAPACITY: usize = mesh::STAGE_VERTICES
    + scene::MAX_SHAPES * mesh::SHELL_VERTICES_MAX
    + 24
    + mesh::PLAYHEAD_VERTICES;

/// Vertex capacity of `solid_vertex_buf`: every shape's solid body (sized for
/// the largest primitive) plus the selected shape's six resize handles.
const SOLID_VERTEX_CAPACITY: usize =
    scene::MAX_SHAPES * mesh::SOLID_VERTICES_MAX + 6 * mesh::HANDLE_VERTICES;

impl StageResources {
    /// Builds the line + solid pipelines, their vertex buffers, and the
    /// uniform.
    fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("stage shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/stage.wgsl").into()),
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("stage uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("stage bind layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("stage bind group"),
            layout: &bind_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });

        let vertex_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("stage vertices"),
            size: (VERTEX_CAPACITY * std::mem::size_of::<mesh::Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let solid_vertex_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("stage solid vertices"),
            size: (SOLID_VERTEX_CAPACITY * std::mem::size_of::<mesh::SolidVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("stage pipeline layout"),
            bind_group_layouts: &[Some(&bind_layout)],
            ..Default::default()
        });
        // The pass now carries a depth attachment (`NativeOptions::
        // depth_buffer`), so both pipelines must declare a matching state.
        let depth_state = |write: bool, compare: wgpu::CompareFunction| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("stage pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<mesh::Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            // Lines test against the solids (drawn first) but never write —
            // LessEqual so wire detail sitting on a surface still passes.
            depth_stencil: Some(depth_state(false, wgpu::CompareFunction::LessEqual)),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let solid_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("stage solid pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_solid"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<mesh::SolidVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_solid"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            // No culling: the shells are open surfaces seen from both sides.
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: Some(depth_state(true, wgpu::CompareFunction::Less)),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            solid_pipeline,
            bind_group,
            uniform_buf,
            vertex_buf,
            solid_vertex_buf,
        }
    }
}

/// The per-frame paint callback: uploads the uniforms + line list, then draws.
///
/// Assumes at most one stage viewport per frame: every callback's `prepare`
/// (and its `write_buffer`) runs before the shared render pass, so with two
/// viewports the last write would win and both would share one camera/scene.
struct StageCallback {
    uniforms: Uniforms,
    /// The frame's full line list (≤ `VERTEX_CAPACITY`, enforced by
    /// `MAX_SHAPES`).
    vertices: Vec<mesh::Vertex>,
    /// The frame's solid list (≤ `SOLID_VERTEX_CAPACITY`).
    solids: Vec<mesh::SolidVertex>,
}

impl egui_wgpu::CallbackTrait for StageCallback {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(res) = callback_resources.get::<StageResources>() {
            queue.write_buffer(&res.uniform_buf, 0, bytemuck::bytes_of(&self.uniforms));
            queue.write_buffer(&res.vertex_buf, 0, bytemuck::cast_slice(&self.vertices));
            queue.write_buffer(&res.solid_vertex_buf, 0, bytemuck::cast_slice(&self.solids));
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        let Some(res) = callback_resources.get::<StageResources>() else {
            return;
        };
        render_pass.set_bind_group(0, &res.bind_group, &[]);
        // Solids first (they write depth), then the lines test against them.
        render_pass.set_pipeline(&res.solid_pipeline);
        render_pass.set_vertex_buffer(0, res.solid_vertex_buf.slice(..));
        render_pass.draw(0..self.solids.len() as u32, 0..1);
        render_pass.set_pipeline(&res.pipeline);
        render_pass.set_vertex_buffer(0, res.vertex_buf.slice(..));
        render_pass.draw(0..self.vertices.len() as u32, 0..1);
    }
}
