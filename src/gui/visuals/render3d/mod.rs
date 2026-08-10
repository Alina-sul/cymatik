//! The 3D stage viewport: a raw wgpu/WGSL wireframe stage rendered inside the
//! egui pass via `egui_wgpu::CallbackTrait`, with a hand-written orbit camera
//! and placeable shapes (Phase B1).
//!
//! Input routing: drag on a shape moves it (in the time/pitch plane, or the
//! floor plane with ⇧ held); drag on empty space orbits; scroll zooms; a click
//! selects. The toolbar above the canvas adds, resizes, and deletes bars.
//!
//! GPU resources (pipeline + buffers) are created once at startup and stored in
//! egui-wgpu's `callback_resources`; per frame the callback writes one small
//! uniform plus the shapes' line vertices. The audio thread is never involved.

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
/// selection is marked by an interior lattice, not by dimming the rest).
const SHAPE_BRIGHTNESS: f32 = 1.0;
/// Contour alpha for a muted shape — faint, so it reads as present but silent.
const MUTED_ALPHA: f32 = 0.3;
/// Sculpt brush strength per screen point of drag along the surface normal.
const SCULPT_SENSITIVITY: f32 = 0.01;

/// An in-progress drag on a shape: either a move/resize in a plane, or a
/// sculpt stroke on the surface (⌘).
enum Drag {
    Move(DragMove),
    Sculpt(DragSculpt),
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

    // Rebuild the full line list: frame + grid in the accent, every shape as
    // its displaced shell in its pitch's map color at full brightness (the
    // selected one gains its AABB outline + an interior lattice), the playhead
    // in the accent.
    let accent_rgb = linear_rgb(accent);
    let mut vertices = Vec::with_capacity(VERTEX_CAPACITY);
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
        let alpha = if s.muted { MUTED_ALPHA } else { 1.0 };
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
        let hull = envelope_hull(&s.voice);
        mesh::push_primitive_shell(
            &mut vertices,
            s.primitive,
            s.center,
            s.half,
            &mesh::SurfaceMotion {
                amps: &amps,
                count: partials,
                hull: &hull,
                cycle_scale: m.pitch_ratio,
                breath: m.amp_scale,
                drive: s.voice.drive,
                sculpt: &s.sculpt,
            },
            [c[0], c[1], c[2], alpha],
        );
        if view.scene.selected == Some(i) {
            // The AABB outline is the resize affordance — shown only while ⌥
            // (the resize modifier) is held, so the eye sees clay, not a cage;
            // the lattice marks the selection.
            if ui.input(|inp| inp.modifiers.alt) {
                mesh::push_box_lines(&mut vertices, s.center, s.half, [c[0], c[1], c[2], 0.35]);
            }
            mesh::push_selection_mesh(&mut vertices, s.center, s.half, c);
        }
    }
    mesh::push_playhead_lines(&mut vertices, view.playhead, accent_rgb);
    // The buffer is allocated at VERTEX_CAPACITY once; an oversized
    // write_buffer would panic in wgpu, so guard the invariant here.
    debug_assert!(vertices.len() <= VERTEX_CAPACITY);
    vertices.truncate(VERTEX_CAPACITY);

    let uniforms = Uniforms {
        mvp: view.camera.view_proj(aspect).cols,
    };
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(
        rect,
        StageCallback { uniforms, vertices },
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
            ui.weak("size + sound: right panel · ⌥drag = resize · ⌘drag = sculpt");
        });
    } else {
        ui.weak(
            "drag = move (⇧ floor) · ⌥drag = resize (⇧⌥ = depth) · ⌘drag = sculpt · space = orbit",
        );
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
        view.drag = view.scene.pick(&ray).and_then(|index| {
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
                    screen_dir: screen_direction(&cam, aspect, rect, anchor.point, anchor.normal),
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
                        shape.resize_length(((p.x - drag.center.x).abs() + drag.offset.x).max(0.0));
                        if drag.axis == 1 {
                            shape.half.z = ((p.z - drag.center.z).abs() + drag.offset.z).max(0.0);
                            shape.clamp_to_stage();
                            shape.refresh_wave(); // depth → number of partials
                        } else {
                            shape.half.y = ((p.y - drag.center.y).abs() + drag.offset.y).max(0.0);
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

    if response.hovered() {
        // Read, not consumed: if this viewport ever moves inside a
        // `ScrollArea`, the scroll will drive both it and the zoom.
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            view.camera.zoom(-scroll);
        }
        // Hint that shapes are grabbable.
        if let Some(pos) = ui.input(|i| i.pointer.hover_pos())
            && view.scene.pick(&ray_at(pos)).is_some()
        {
            ui.output_mut(|o| o.cursor_icon = CursorIcon::Grab);
        }
    }
}

/// The long-lived GPU objects, created once and kept in `callback_resources`.
struct StageResources {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform_buf: wgpu::Buffer,
    /// The whole line list (frame + shapes + playhead), rewritten each frame.
    vertex_buf: wgpu::Buffer,
}

/// Vertex capacity of `vertex_buf`: the stage frame, every shape's displaced
/// shell (sized for the largest primitive), the selected shape's AABB outline
/// (24 vertices) + selection lattice, and the playhead plane's outline.
const VERTEX_CAPACITY: usize = mesh::STAGE_VERTICES
    + scene::MAX_SHAPES * mesh::SHELL_VERTICES_MAX
    + 24
    + mesh::SELECTION_MESH_VERTICES
    + mesh::PLAYHEAD_VERTICES;

impl StageResources {
    /// Builds the line pipeline, the stage + shape vertex buffers, and the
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

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("stage pipeline layout"),
            bind_group_layouts: &[Some(&bind_layout)],
            ..Default::default()
        });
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
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            bind_group,
            uniform_buf,
            vertex_buf,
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
        render_pass.set_pipeline(&res.pipeline);
        render_pass.set_bind_group(0, &res.bind_group, &[]);
        render_pass.set_vertex_buffer(0, res.vertex_buf.slice(..));
        render_pass.draw(0..self.vertices.len() as u32, 0..1);
    }
}
