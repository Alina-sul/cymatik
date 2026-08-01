//! The 3D stage viewport (Phase B0): a raw wgpu/WGSL wireframe box rendered
//! inside the egui pass via `egui_wgpu::CallbackTrait`, with a hand-written
//! orbit camera (drag to orbit, scroll to zoom).
//!
//! GPU resources (pipeline + buffers) are created once at startup and stored in
//! egui-wgpu's `callback_resources`; per frame the callback only writes one
//! small uniform. The audio thread is never involved.

pub mod camera;
pub mod mesh;

use bytemuck::{Pod, Zeroable};
use camera::OrbitCamera;
use eframe::egui::{self, Color32, Rgba, Sense, Vec2};
use eframe::egui_wgpu::{self, wgpu};

/// The per-frame shader uniforms: camera matrix + accent tint.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    mvp: [[f32; 4]; 4],
    tint: [f32; 4],
}

/// GUI-side viewport state: the orbit camera plus whether the wgpu resources
/// exist (false under the glow fallback renderer).
#[derive(Default)]
pub struct StageView {
    pub camera: OrbitCamera,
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

/// Fills the available area with the stage viewport: draws the wireframe box
/// through the paint callback and applies drag-orbit / scroll-zoom input.
pub fn viewport(ui: &mut egui::Ui, view: &mut StageView, accent: Color32) {
    if !view.available {
        super::placeholder(
            ui,
            ui.available_height(),
            "3D — stage",
            "wgpu renderer unavailable",
        );
        return;
    }

    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), ui.available_height()),
        Sense::drag(),
    );

    if response.dragged() {
        let d = response.drag_delta();
        view.camera.orbit(d.x, d.y);
    }
    if response.hovered() {
        // Read, not consumed: if this viewport ever moves inside a
        // `ScrollArea`, the scroll will drive both it and the zoom.
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            view.camera.zoom(-scroll);
        }
    }

    // Backing panel matching the 2D scope, then the 3D lines on top.
    ui.painter_at(rect)
        .rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);

    let aspect = rect.width() / rect.height().max(1.0);
    let tint = Rgba::from(accent);
    let uniforms = Uniforms {
        mvp: view.camera.view_proj(aspect).cols,
        tint: [tint.r(), tint.g(), tint.b(), tint.a()],
    };
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(
        rect,
        StageCallback { uniforms },
    ));
}

/// The long-lived GPU objects, created once and kept in `callback_resources`.
struct StageResources {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform_buf: wgpu::Buffer,
    vertex_buf: wgpu::Buffer,
    vertex_count: u32,
}

impl StageResources {
    /// Builds the line pipeline, the stage vertex buffer, and the uniform.
    fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        use wgpu::util::DeviceExt;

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

        let vertices = mesh::stage_lines();
        let vertex_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("stage vertices"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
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
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32],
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
            vertex_count: vertices.len() as u32,
        }
    }
}

/// The per-frame paint callback: uploads the uniforms, then draws the lines.
///
/// Assumes at most one stage viewport per frame: every callback's `prepare`
/// (and its `write_buffer`) runs before the shared render pass, so with two
/// viewports the last uniform write would win and both would share one camera.
struct StageCallback {
    uniforms: Uniforms,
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
        render_pass.draw(0..res.vertex_count, 0..1);
    }
}
