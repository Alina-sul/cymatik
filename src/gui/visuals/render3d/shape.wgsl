// The sound shape: a wireframe sphere whose surface is pushed outward by the
// spectrum. Each vertex's height (latitude) maps to a frequency; that
// frequency's magnitude displaces the vertex radially. A pure tone bulges one
// ring; a rich, complex sound bulges many — so the shape's spikiness *is* the
// sound's complexity. Rotated over time and colored by the color map.

const BINS: u32 = 256u;

struct Uniforms {
    mvp: mat4x4<f32>,
    // dominant color (rgb) from the color map.
    color: vec4<f32>,
    // x: displacement scale.
    params: vec4<f32>,
    // Per-frequency displacement, 0..1 (packed 4 per vec4 → 256 values).
    spectrum: array<vec4<f32>, 64>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) disp: f32,
};

fn sample_spectrum(i: u32) -> f32 {
    let idx = min(i, BINS - 1u);
    return u.spectrum[idx / 4u][idx % 4u];
}

@vertex
fn vs_main(@location(0) pos: vec3<f32>) -> VsOut {
    // Latitude (y in [-1,1]) → frequency bin: bottom = low, top = high.
    let t = clamp(pos.y * 0.5 + 0.5, 0.0, 1.0);
    let bin = u32(t * f32(BINS - 1u));
    let disp = sample_spectrum(bin) * u.params.x;

    let displaced = pos * (1.0 + disp);

    var out: VsOut;
    out.clip = u.mvp * vec4<f32>(displaced, 1.0);
    out.disp = disp;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Base wire glow, brightening where the surface bulges.
    let intensity = 0.35 + 0.65 * clamp(in.disp * 2.0, 0.0, 1.0);
    return vec4<f32>(u.color.rgb * intensity, 1.0);
}
