// The look of a VHS tape or an old camcorder, over a camera's whole picture:
// colour that smears sideways, lines that wobble, a band of bad tracking that
// rolls down, snow, and dark lines between the bright ones.

#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

@group(0) @binding(0) var screen: texture_2d<f32>;
@group(0) @binding(1) var screen_sampler: sampler;

// Must match `VhsUniform` in vhs.rs. All 0 to 1 except `time`.
struct Vhs {
    scanlines: f32,
    noise: f32,
    bleed: f32,
    wobble: f32,
    tracking: f32,
    colour: f32,
    time: f32,
    _pad: f32,
}
@group(0) @binding(2) var<uniform> vhs: Vhs;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

// The picture holds light as it is in the world; the tape works on what the
// eye sees, so noise and smearing are done on screen brightness.
fn to_screen(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3(0.0)), vec3(1.0 / 2.2));
}

fn to_light(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3(0.0)), vec3(2.2));
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.299, 0.587, 0.114));
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(screen));
    let t = vhs.time;
    var uv = in.uv;
    let line = floor(uv.y * size.y);

    // A band of bad tracking that rolls down the picture now and then.
    let band_y = fract(t * 0.06) * 1.3 - 0.15;
    let band = smoothstep(0.07, 0.0, abs(uv.y - band_y)) * vhs.tracking;
    // Every line a little off, and a slow wave.
    let jitter = (hash(vec2(line, floor(t * 30.0))) - 0.5) * 0.004 * vhs.wobble;
    let wave = sin(uv.y * 30.0 + t * 1.7) * 0.0012 * vhs.wobble;
    uv.x += jitter + wave + band * (hash(vec2(line, floor(t * 60.0))) * 0.04 - 0.01);

    // Sharp brightness, blurry colour pulled to the right, like the tape stores it.
    let px = 1.0 / size.x;
    let sharp = to_screen(textureSample(screen, screen_sampler, uv).rgb);
    var smear = sharp;
    for (var i = 1; i <= 5; i++) {
        let offset = px * f32(i) * 1.6 * vhs.bleed;
        smear += to_screen(textureSample(screen, screen_sampler, uv - vec2(offset, 0.0)).rgb);
    }
    smear /= 6.0;
    let y = luma(sharp);
    let chroma = (smear - vec3(luma(smear))) * vhs.colour;
    var c = vec3(y) + chroma;

    // Snow, and white streaks in the bad band.
    let n = hash(in.uv * size + vec2(t * 91.0, t * 37.0)) - 0.5;
    c += n * 0.16 * vhs.noise;
    let streak = step(0.985 - band * 0.2, hash(vec2(floor(in.uv.x * size.x / 6.0), line + floor(t * 60.0))));
    c += streak * band * 0.7;

    // Every other line darker.
    let odd = floor(in.position.y) % 2.0;
    c *= 1.0 - vhs.scanlines * 0.4 * odd;

    // Washed out blacks and slightly dark corners.
    c = mix(vec3(0.04 * vhs.noise), vec3(1.0), c);
    let edge = in.uv - 0.5;
    c *= 1.0 - dot(edge, edge) * 0.5 * vhs.scanlines;

    return vec4(to_light(clamp(c, vec3(0.0), vec3(1.0))), 1.0);
}
