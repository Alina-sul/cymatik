// Cymatics: a Chladni standing-wave pattern on a square plate, driven by sound.
//
// A vibrating plate has nodal lines where it doesn't move; on a real plate sand
// collects there, drawing geometric figures. For a square plate the standing
// wave is cos(nπx)cos(mπy) − cos(mπx)cos(nπy); the pattern is where that ≈ 0.
// The mode numbers n, m grow with the sound's pitch and brightness, the glow
// with its loudness, and the color comes from the color map.

struct Uniforms {
    // x, y, width, height of the viewport in physical pixels.
    rect: vec4<f32>,
    // time (s), dominant frequency (Hz), rms (0..1), spectral centroid (Hz).
    params: vec4<f32>,
    // dominant color (rgb) from the color map.
    color: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> @builtin(position) vec4<f32> {
    // A single triangle that covers the whole viewport.
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0),
    );
    return vec4<f32>(pos[vid], 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    // Normalized position within the widget, in [-1, 1], aspect-corrected so the
    // plate stays square.
    let uv = (frag.xy - u.rect.xy) / u.rect.zw;
    let aspect = u.rect.z / u.rect.w;
    var p = uv * 2.0 - vec2<f32>(1.0, 1.0);
    p.x = p.x * aspect;

    let time = u.params.x;
    let freq = u.params.y;
    let rms = u.params.z;
    let centroid = u.params.w;

    // Mode numbers from the sound: higher pitch / brighter → finer patterns.
    let n = 2.0 + floor(freq / 110.0);
    let m = 2.0 + floor(centroid / 400.0);

    // Slowly rotate the standing wave so a held note keeps evolving.
    let a = time * 0.15;
    let pi = 3.14159265;
    let chladni =
          cos(n * pi * p.x + a) * cos(m * pi * p.y)
        - cos(m * pi * p.x)     * cos(n * pi * p.y + a);

    // Glow along the nodal lines (chladni ≈ 0).
    let line = 1.0 - smoothstep(0.0, 0.06, abs(chladni));

    // Intensity follows loudness (faint at rest, bright when playing).
    let intensity = line * (0.12 + 0.88 * rms);
    return vec4<f32>(u.color.rgb * intensity, 1.0);
}
