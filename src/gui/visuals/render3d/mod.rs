//! The 3D viewport: raw wgpu/WGSL, rendered through egui's own pass via
//! [`egui_wgpu::CallbackTrait`]. Two modes:
//!
//! * **Shape** — a wireframe sphere displaced by the spectrum (a rotating "sound
//!   shape": pure tone → smooth, rich/complex sound → spiky). The 3D analog of
//!   the oscilloscope.
//! * **Cymatics** — a fullscreen Chladni standing-wave pattern (a bonus).
//!
//! Both are driven by the live feature vector and colored by the color map;
//! neither touches the audio thread. [`init`] builds the pipelines once at
//! startup; [`paint`] issues one frame.

mod mat4;
mod sphere;

use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};
use eframe::wgpu::util::DeviceExt;

/// Number of frequency bins the shape samples (packed 4 per `vec4` in the shader).
pub const SHAPE_BINS: usize = 256;

/// `f32`s in the shape uniform block: mvp(16) + color(4) + params(4) + spectrum(256).
const SHAPE_FLOATS: usize = 16 + 4 + 4 + SHAPE_BINS;
/// `f32`s in the cymatics uniform block: rect(4) + params(4) + color(4).
const CYMATICS_FLOATS: usize = 12;

// Camera / animation.
const FOVY: f32 = std::f32::consts::FRAC_PI_4;
const CAM_DIST: f32 = 3.2;
const TILT: f32 = 0.35;
const SPIN: f32 = 0.4;
const DISP_SCALE: f32 = 0.8;

// Sphere resolution.
const STACKS: usize = 24;
const SLICES: usize = 32;

/// Which 3D visualization is shown.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode3d {
    Shape,
    Cymatics,
}

/// GPU resources, created once and stored in egui's callback-resource map.
struct Resources {
    shape_pipeline: wgpu::RenderPipeline,
    shape_bind_group: wgpu::BindGroup,
    shape_uniform: wgpu::Buffer,
    shape_vertices: wgpu::Buffer,
    shape_indices: wgpu::Buffer,
    shape_index_count: u32,

    cymatics_pipeline: wgpu::RenderPipeline,
    cymatics_bind_group: wgpu::BindGroup,
    cymatics_uniform: wgpu::Buffer,
}

/// Builds both pipelines + their buffers and stashes them in the render state's
/// callback resources. Call once at startup.
pub fn init(render_state: &egui_wgpu::RenderState) {
    let device = &render_state.device;
    let format = render_state.target_format;

    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("render3d_bgl"),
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
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("render3d_pl"),
        bind_group_layouts: &[Some(&bgl)],
        immediate_size: 0,
    });

    // --- Shape (wireframe sphere) ---
    let (positions, indices) = sphere::wire_sphere(STACKS, SLICES);
    let shape_vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("shape_vertices"),
        contents: bytemuck::cast_slice(&positions),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let shape_indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("shape_indices"),
        contents: bytemuck::cast_slice(&indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    let shape_uniform = uniform_buffer(device, "shape_uniform", SHAPE_FLOATS);
    let shape_bind_group = bind_group(device, &bgl, "shape_bg", &shape_uniform);

    let shape_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("shape_shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shape.wgsl").into()),
    });
    let vertex_attrs = wgpu::vertex_attr_array![0 => Float32x3];
    let shape_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("shape_pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shape_shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: (3 * std::mem::size_of::<f32>()) as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &vertex_attrs,
            }],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shape_shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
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

    // --- Cymatics (fullscreen shader) ---
    let cymatics_uniform = uniform_buffer(device, "cymatics_uniform", CYMATICS_FLOATS);
    let cymatics_bind_group = bind_group(device, &bgl, "cymatics_bg", &cymatics_uniform);
    let cymatics_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("cymatics_shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("cymatics.wgsl").into()),
    });
    let cymatics_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("cymatics_pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &cymatics_shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &cymatics_shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    render_state
        .renderer
        .write()
        .callback_resources
        .insert(Resources {
            shape_pipeline,
            shape_bind_group,
            shape_uniform,
            shape_vertices,
            shape_indices,
            shape_index_count: indices.len() as u32,
            cymatics_pipeline,
            cymatics_bind_group,
            cymatics_uniform,
        });
}

fn uniform_buffer(device: &wgpu::Device, label: &str, floats: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (floats * std::mem::size_of::<f32>()) as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    label: &str,
    buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    })
}

/// Draws the 3D viewport filling the available space of `ui`.
///
/// * `mode` — shape or cymatics.
/// * `time` — animation clock (s); `color` — sRGB `[r,g,b]` from the color map.
/// * `freq` / `centroid` (Hz), `rms01` (0–1) — for the cymatics mode.
/// * `spectrum` — per-frequency displacement (0–1) for the shape mode.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    ui: &mut egui::Ui,
    mode: Mode3d,
    time: f32,
    color: [f32; 3],
    freq: f32,
    rms01: f32,
    centroid: f32,
    spectrum: &[f32; SHAPE_BINS],
) {
    let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
    let bg = ui.visuals().extreme_bg_color;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, bg);

    let callback: Box<dyn egui_wgpu::CallbackTrait> = match mode {
        Mode3d::Shape => Box::new(ShapeCallback {
            rect,
            time,
            color,
            spectrum: *spectrum,
        }),
        Mode3d::Cymatics => Box::new(CymaticsCallback {
            rect,
            time,
            freq,
            rms01,
            centroid,
            color,
        }),
    };
    painter.add(egui_wgpu::Callback::new_paint_callback(
        rect,
        DynCallback(callback),
    ));
}

/// Wraps a boxed callback so `paint` can pick a mode at runtime.
struct DynCallback(Box<dyn egui_wgpu::CallbackTrait>);

impl egui_wgpu::CallbackTrait for DynCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen_descriptor: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        self.0
            .prepare(device, queue, screen_descriptor, encoder, resources)
    }

    fn paint(
        &self,
        info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        self.0.paint(info, render_pass, resources);
    }
}

/// The sound-shape (wireframe sphere) frame data.
struct ShapeCallback {
    rect: egui::Rect,
    time: f32,
    color: [f32; 3],
    spectrum: [f32; SHAPE_BINS],
}

impl egui_wgpu::CallbackTrait for ShapeCallback {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(res) = resources.get::<Resources>() {
            let aspect = (self.rect.width() / self.rect.height()).max(0.01);
            let proj = mat4::perspective(FOVY, aspect, 0.1, 100.0);
            let view = mat4::translation(0.0, 0.0, -CAM_DIST);
            let model = mat4::mul(&mat4::rotation_x(TILT), &mat4::rotation_y(self.time * SPIN));
            let mvp = mat4::mul(&proj, &mat4::mul(&view, &model));

            let mut data = [0.0f32; SHAPE_FLOATS];
            data[..16].copy_from_slice(&mvp);
            data[16..19].copy_from_slice(&self.color);
            data[19] = 1.0;
            data[20] = DISP_SCALE;
            data[21] = SHAPE_BINS as f32;
            data[24..24 + SHAPE_BINS].copy_from_slice(&self.spectrum);
            queue.write_buffer(&res.shape_uniform, 0, bytemuck::cast_slice(&data));
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(res) = resources.get::<Resources>() {
            render_pass.set_pipeline(&res.shape_pipeline);
            render_pass.set_bind_group(0, &res.shape_bind_group, &[]);
            render_pass.set_vertex_buffer(0, res.shape_vertices.slice(..));
            render_pass.set_index_buffer(res.shape_indices.slice(..), wgpu::IndexFormat::Uint16);
            render_pass.draw_indexed(0..res.shape_index_count, 0, 0..1);
        }
    }
}

/// The cymatics (fullscreen Chladni) frame data.
struct CymaticsCallback {
    rect: egui::Rect,
    time: f32,
    freq: f32,
    rms01: f32,
    centroid: f32,
    color: [f32; 3],
}

impl egui_wgpu::CallbackTrait for CymaticsCallback {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(res) = resources.get::<Resources>() {
            let ppp = screen_descriptor.pixels_per_point;
            let data: [f32; CYMATICS_FLOATS] = [
                self.rect.min.x * ppp,
                self.rect.min.y * ppp,
                self.rect.width() * ppp,
                self.rect.height() * ppp,
                self.time,
                self.freq,
                self.rms01,
                self.centroid,
                self.color[0],
                self.color[1],
                self.color[2],
                1.0,
            ];
            queue.write_buffer(&res.cymatics_uniform, 0, bytemuck::cast_slice(&data));
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(res) = resources.get::<Resources>() {
            render_pass.set_pipeline(&res.cymatics_pipeline);
            render_pass.set_bind_group(0, &res.cymatics_bind_group, &[]);
            render_pass.draw(0..3, 0..1);
        }
    }
}
