// A view's picture made ready for the screen, lit per pixel (see `picture.rs`):
// its exposure, tone mapping, then the level's colour levels and dither. Read
// after bloom, before the screen effects.

#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

// `shader_numbers` in `picture.rs`.
struct Picture {
    // Times the light.
    exposure: f32,
    toe: f32,
    shoulder: f32,
    // 0: brighter light is cut off, exposure left out.
    tone_mapping: f32,
    color_levels: f32,
    dither: f32,
    unused_a: f32,
    unused_b: f32,
}

@group(0) @binding(0) var view_light: texture_2d<f32>;
@group(0) @binding(1) var<uniform> picture: Picture;

// As TOE_REACH and WHITENING in `picture.rs`.
const TOE_REACH: f32 = 0.1;
const WHITENING: f32 = 0.15;

// As `tone_map` in `picture.rs`.
fn tone_map(light: vec3<f32>) -> vec3<f32> {
    let color = light * picture.exposure;
    let peak = max(color.r, max(color.g, color.b));
    if peak <= 0.0 {
        return vec3<f32>(0.0);
    }
    let after_toe = peak * peak / (peak + TOE_REACH * picture.toe);
    var to = after_toe;
    let start = 1.0 - picture.shoulder;
    if to > start {
        let over = to - start;
        to = start + picture.shoulder * over / (over + picture.shoulder);
    }
    let whiter = 1.0 - 1.0 / (WHITENING * (after_toe - to) + 1.0);
    // Mixed in square roots, close to how bright things look: mixed as light, a
    // little white turns pink to salmon and cyan to mint.
    let mixed = mix(sqrt(color * (to / peak)), vec3<f32>(sqrt(to)), whiter);
    return mixed * mixed;
}

// The same pattern as in `nos_vertex_lit.wgsl`.
fn bayer4(p: vec2<f32>) -> f32 {
    let x = u32(p.x) % 4u;
    let y = u32(p.y) % 4u;
    var m = array<f32, 16>(
        0.0, 8.0, 2.0, 10.0,
        12.0, 4.0, 14.0, 6.0,
        3.0, 11.0, 1.0, 9.0,
        15.0, 7.0, 13.0, 5.0,
    );
    return (m[y * 4u + x] + 0.5) / 16.0;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let light = textureLoad(view_light, vec2<i32>(in.position.xy), 0);
    var color = max(light.rgb, vec3<f32>(0.0));
    if picture.tone_mapping > 0.5 {
        color = tone_map(color);
    }
    color = min(color, vec3<f32>(1.0));
    if picture.color_levels > 0.0 {
        var threshold = 0.5;
        if picture.dither > 0.5 {
            threshold = bayer4(in.position.xy);
        }
        // As `nos_vertex_lit.wgsl` does it to each surface.
        var srgb = pow(color, vec3<f32>(1.0 / 2.2));
        srgb = floor(srgb * picture.color_levels + threshold) / picture.color_levels;
        color = pow(clamp(srgb, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
    }
    return vec4<f32>(color, light.a);
}
