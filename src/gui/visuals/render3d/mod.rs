//! The 3D viewport: a raw wgpu/WGSL cymatics (Chladni standing-wave)
//! visualization, driven by the live feature vector and colored by the color
//! map. It renders through egui's own wgpu pass via [`egui_wgpu::CallbackTrait`]
//! — a fullscreen triangle plus a fragment shader, no meshes or camera.
//!
//! [`init`] builds the pipeline once at startup (needs the wgpu render state);
//! [`paint`] issues one frame with the current uniforms.

use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};

/// Number of `f32`s in the uniform block (see `cymatics.wgsl`): rect(4) +
/// params(4) + color(4).
const UNIFORM_FLOATS: usize = 12;

/// GPU resources, stored in egui's callback-resource map (created once).
struct Resources {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform_buffer: wgpu::Buffer,
}

/// Builds the render pipeline + uniform buffer and stashes them in the render
/// state's callback resources. Call once at startup.
pub fn init(render_state: &egui_wgpu::RenderState) {
    let device = &render_state.device;

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("cymatics_shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("cymatics.wgsl").into()),
    });

    let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("cymatics_uniforms"),
        size: (UNIFORM_FLOATS * std::mem::size_of::<f32>()) as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("cymatics_bgl"),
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
        label: Some("cymatics_bg"),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform_buffer.as_entire_binding(),
        }],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("cymatics_pl"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("cymatics_pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(render_state.target_format.into())],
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
            pipeline,
            bind_group,
            uniform_buffer,
        });
}

/// Draws the cymatics viewport filling the available space of `ui`.
///
/// * `time` — animation clock in seconds.
/// * `freq` / `centroid` — Hz; `rms01` — loudness in `[0, 1]`.
/// * `color` — dominant sRGB color `[r, g, b]` in `[0, 1]` from the color map.
pub fn paint(ui: &mut egui::Ui, time: f32, freq: f32, rms01: f32, centroid: f32, color: [f32; 3]) {
    let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
    let callback = CymaticsCallback {
        rect,
        time,
        freq,
        rms01,
        centroid,
        color,
    };
    ui.painter()
        .add(egui_wgpu::Callback::new_paint_callback(rect, callback));
}

/// One frame's worth of uniform data, carried into egui's wgpu pass.
struct CymaticsCallback {
    /// Widget rect in points (converted to physical pixels in `prepare`).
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
            let data: [f32; UNIFORM_FLOATS] = [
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
            queue.write_buffer(&res.uniform_buffer, 0, bytemuck::cast_slice(&data));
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
            render_pass.set_pipeline(&res.pipeline);
            render_pass.set_bind_group(0, &res.bind_group, &[]);
            render_pass.draw(0..3, 0..1);
        }
    }
}
