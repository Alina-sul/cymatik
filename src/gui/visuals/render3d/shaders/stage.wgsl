// Stage viewport shader: transforms line-list vertices by the camera's
// view-projection and tints them with the theme accent; the per-vertex `shade`
// scales the tint's alpha (box edges bright, floor grid dim).

struct Uniforms {
    mvp: mat4x4<f32>,
    tint: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) shade: f32,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) alpha: f32,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    out.clip = u.mvp * vec4<f32>(in.pos, 1.0);
    out.alpha = in.shade;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(u.tint.rgb, u.tint.a * in.alpha);
}
