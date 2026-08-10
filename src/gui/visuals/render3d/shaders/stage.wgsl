// Stage viewport shader: transforms vertices by the camera's view-projection.
// Two entry-point pairs share the one uniform:
//  - vs_main/fs_main — the line list (stage frame, wire ripple detail,
//    playhead), every vertex carrying its own straight-alpha RGBA color.
//  - vs_solid/fs_solid — the solid shells + resize handles (triangle list),
//    lit by a fixed key light. The lighting is presentational only — the
//    sound lives in the displacement, not the shading.

struct Uniforms {
    mvp: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    out.clip = u.mvp * vec4<f32>(in.pos, 1.0);
    out.color = in.color;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return in.color;
}

struct SolidVsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
};

struct SolidVsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec4<f32>,
};

// Fixed key light (world space) and the ambient/diffuse split. abs(dot) shades
// both faces the same, since the open shells are drawn unculled.
const LIGHT_DIR: vec3<f32> = vec3<f32>(0.3652, 0.8347, 0.4696); // normalized (0.35, 0.8, 0.45)
const AMBIENT: f32 = 0.35;
const DIFFUSE: f32 = 0.65;

@vertex
fn vs_solid(in: SolidVsIn) -> SolidVsOut {
    var out: SolidVsOut;
    out.clip = u.mvp * vec4<f32>(in.pos, 1.0);
    out.normal = in.normal;
    out.color = in.color;
    return out;
}

@fragment
fn fs_solid(in: SolidVsOut) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let lit = AMBIENT + DIFFUSE * abs(dot(n, LIGHT_DIR));
    return vec4<f32>(in.color.rgb * lit, in.color.a);
}
