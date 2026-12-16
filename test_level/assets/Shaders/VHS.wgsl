// The Apartment's tape look, as a screen effect (the engine's post-process
// shaders, like a post-process material in Unreal): colour that smears
// sideways, lines that wobble, a band of bad tracking that rolls down, snow,
// and dark lines between the bright ones. Put on a camera in its Details
// (Post Process Materials, where its settings below show with these comments)
// or from code with screen.add_effect(camera, "Shaders/VHS.wgsl") and
// screen.set_effect_value. The defaults are a security camera's.

#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import nos::screen_effect::{screen_colour, screen_info}

struct Settings {
    /// Dark lines between the bright ones, 0 to 1.
    scanlines: f32, // = 0.6
    /// Snow, 0 to 1.
    noise: f32, // = 0.45
    /// How far colour smears to the side, 0 to 1.
    bleed: f32, // = 0.3
    /// Lines that sit a little off and sway, 0 to 1.
    wobble: f32, // = 0.25
    /// A band of bad tracking that rolls down the picture, 0 to 1.
    tracking: f32, // = 0.1
    /// 0 is black and white, 1 full colour.
    colour: f32, // = 0.15
    /// A colour cast over the tape (white for none).
    tint: vec3<f32>, // colour = 1, 1, 1
}
@group(0) @binding(3) var<uniform> settings: Settings;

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
    let size = screen_info.size;
    // Kept small, so the shader's numbers stay exact.
    let t = screen_info.time % 1000.0;
    var uv = in.uv;
    let line = floor(uv.y * size.y);

    // A band of bad tracking that rolls down the picture now and then.
    let band_y = fract(t * 0.06) * 1.3 - 0.15;
    let band = smoothstep(0.07, 0.0, abs(uv.y - band_y)) * settings.tracking;
    // Every line a little off, and a slow wave.
    let jitter = (hash(vec2(line, floor(t * 30.0))) - 0.5) * 0.004 * settings.wobble;
    let wave = sin(uv.y * 30.0 + t * 1.7) * 0.0012 * settings.wobble;
    uv.x += jitter + wave + band * (hash(vec2(line, floor(t * 60.0))) * 0.04 - 0.01);

    // Sharp brightness, blurry colour pulled to the right, like the tape stores it.
    let px = 1.0 / size.x;
    let sharp = to_screen(screen_colour(uv).rgb);
    var smear = sharp;
    for (var i = 1; i <= 5; i++) {
        let offset = px * f32(i) * 1.6 * settings.bleed;
        smear += to_screen(screen_colour(uv - vec2(offset, 0.0)).rgb);
    }
    smear /= 6.0;
    let y = luma(sharp);
    let chroma = (smear - vec3(luma(smear))) * settings.colour;
    var c = vec3(y) + chroma;

    // Snow, and white streaks in the bad band.
    let n = hash(in.uv * size + vec2(t * 91.0, t * 37.0)) - 0.5;
    c += n * 0.16 * settings.noise;
    let streak = step(0.985 - band * 0.2, hash(vec2(floor(in.uv.x * size.x / 6.0), line + floor(t * 60.0))));
    c += streak * band * 0.7;

    // Every other line darker.
    let odd = floor(in.position.y) % 2.0;
    c *= 1.0 - settings.scanlines * 0.4 * odd;

    // The tape's colour cast.
    c *= to_screen(settings.tint);

    // Washed out blacks and slightly dark corners.
    c = mix(vec3(0.04 * settings.noise), vec3(1.0), c);
    let edge = in.uv - 0.5;
    c *= 1.0 - dot(edge, edge) * 0.5 * settings.scanlines;

    return vec4(to_light(clamp(c, vec3(0.0), vec3(1.0))), 1.0);
}
