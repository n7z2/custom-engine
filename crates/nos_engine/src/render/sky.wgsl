// The sky: a gradient or a picture, stars, a moon or sun, and clouds.
//
// Drawn on a ball around the camera, behind everything. Clouds are a layer
// with a real height and thickness: for every pixel a few steps are taken
// through it, adding up how much cloud is there and how much light gets in.

#import bevy_pbr::{
    forward_io::Vertex,
    mesh_view_bindings::{view, globals},
}

struct Sky {
    top: vec4<f32>,
    horizon: vec4<f32>,
    ground: vec4<f32>,
    // xyz: towards the moon or sun, w: cosine of its size
    disc_dir: vec4<f32>,
    // a: how far its glow reaches
    disc_color: vec4<f32>,
    // rgb: fog, a: how much of it covers the horizon
    haze: vec4<f32>,
    // x: stars, y: lightning now, z: 1 if there's a picture, w: how far it's turned
    extra: vec4<f32>,
    // height, thickness, cover, density
    cloud_shape: vec4<f32>,
    // xy: wind, z: size, w: steps (0: no clouds)
    cloud_move: vec4<f32>,
    cloud_light: vec4<f32>,
    cloud_dark: vec4<f32>,
    // x: colour levels, y: dither, z: 1 if the moon or sun sets behind the
    // horizon (a sky with a time of day), w: how see-through it is
    screen: vec4<f32>,
};

@group(2) @binding(0) var<uniform> sky: Sky;
@group(2) @binding(1) var picture: texture_2d<f32>;
@group(2) @binding(2) var picture_sampler: sampler;

struct SkyVertex {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) direction: vec3<f32>,
};

@vertex
fn vertex(vertex: Vertex) -> SkyVertex {
    var out: SkyVertex;
    out.direction = vertex.position;
    out.clip_position = view.clip_from_world * vec4<f32>(view.world_position + vertex.position * 10.0, 1.0);
    // As far away as possible, behind everything.
    out.clip_position.z = 0.0;
    return out;
}

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q = q + dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2<f32>(0.0, 1.0);
    return mix(
        mix(mix(hash(i + e.xxx), hash(i + e.yxx), u.x), mix(hash(i + e.xyx), hash(i + e.yyx), u.x), u.y),
        mix(mix(hash(i + e.xxy), hash(i + e.yxy), u.x), mix(hash(i + e.xyy), hash(i + e.yyy), u.x), u.y),
        u.z,
    );
}

// How much cloud there is at a place, 0 to 1.
fn cloud(p: vec3<f32>) -> f32 {
    let height = (p.y - sky.cloud_shape.x) / sky.cloud_shape.y;
    if height <= 0.0 || height >= 1.0 {
        return 0.0;
    }
    let wind = vec3<f32>(sky.cloud_move.x, 0.0, sky.cloud_move.y) * globals.time;
    var q = (p - wind) / sky.cloud_move.z;
    var sum = noise(q) * 0.55;
    q = q * 2.03 + vec3<f32>(17.0, globals.time * 0.01, 9.0);
    sum += noise(q) * 0.28;
    q = q * 2.11 + vec3<f32>(5.0, 3.0, 31.0);
    sum += noise(q) * 0.17;
    // Flat below, round on top.
    let round = smoothstep(0.0, 0.15, height) * (1.0 - smoothstep(0.35, 1.0, height) * 0.6);
    let edge = 0.86 - 0.62 * sky.cloud_shape.z;
    return smoothstep(edge, edge + 0.22, sum * (0.55 + 0.45 * round) + 0.12 * round);
}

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

fn stars(dir: vec3<f32>) -> f32 {
    // One star at most per cell of a grid on the direction.
    let p = dir * 90.0;
    let cell = floor(p);
    let chance = hash(cell + 7.0);
    if chance > sky.extra.x * 0.12 {
        return 0.0;
    }
    let place = cell + 0.25 + 0.5 * vec3<f32>(hash(cell), hash(cell + 19.0), hash(cell + 43.0));
    let size = 0.12 + 0.16 * hash(cell + 71.0);
    let twinkle = 0.75 + 0.25 * sin(globals.time * (1.0 + 3.0 * hash(cell + 3.0)) + chance * 900.0);
    return (1.0 - smoothstep(size * 0.4, size, distance(p, place))) * twinkle;
}

@fragment
fn fragment(in: SkyVertex) -> @location(0) vec4<f32> {
    let dir = normalize(in.direction);
    let flash = sky.extra.y;

    var color = mix(sky.horizon.rgb, sky.top.rgb, pow(clamp(dir.y, 0.0, 1.0), 0.55));
    color = mix(color, sky.ground.rgb, smoothstep(0.0, 0.08, -dir.y));
    if sky.extra.z > 0.5 {
        let around = atan2(dir.x, -dir.z) / 6.2831853 + 0.5 + sky.extra.w;
        let up = acos(clamp(dir.y, -1.0, 1.0)) / 3.1415927;
        color = textureSampleLevel(picture, picture_sampler, vec2<f32>(around, up), 0.0).rgb * sky.top.rgb;
    }
    if sky.extra.x > 0.0 && dir.y > 0.0 {
        color += vec3<f32>(stars(dir) * smoothstep(0.0, 0.25, dir.y));
    }
    let toward = dot(dir, sky.disc_dir.xyz);
    let edge = sky.disc_dir.w;
    let soft = max((1.0 - edge) * 0.08, 0.00002);
    // How much of it shows here: all, or faded out and cut off at the horizon.
    let shows = (1.0 - sky.screen.w) * mix(1.0, smoothstep(-0.004, 0.004, dir.y), sky.screen.z);
    color = mix(color, sky.disc_color.rgb, smoothstep(edge - soft, edge + soft, toward) * shows);
    let glow = pow(clamp(toward, 0.0, 1.0), mix(400.0, 6.0, sqrt(sky.disc_color.a))) * sky.disc_color.a;
    color += sky.disc_color.rgb * glow * 0.6 * shows;
    color += vec3<f32>(0.5, 0.55, 0.7) * flash * 0.25;

    // Through the cloud layer.
    let steps = sky.cloud_move.w;
    if steps > 0.5 && abs(dir.y) > 0.015 {
        let eye = view.world_position;
        let a = (sky.cloud_shape.x - eye.y) / dir.y;
        let b = (sky.cloud_shape.x + sky.cloud_shape.y - eye.y) / dir.y;
        let start = max(min(a, b), 0.0);
        let end = min(max(a, b), start + sky.cloud_shape.y * 6.0);
        if end > start {
            let step = (end - start) / steps;
            // A different start per pixel hides the steps, as dithering does.
            var t = start + step * bayer4(in.clip_position.xy);
            var through = 1.0;
            var light = vec3<f32>(0.0);
            for (var i = 0.0; i < steps; i += 1.0) {
                let p = eye + dir * t;
                let here = cloud(p);
                if here > 0.01 {
                    // How much cloud is between here and the light.
                    let cover = cloud(p + sky.disc_dir.xyz * sky.cloud_shape.y * 0.25 * (1.0 - sky.screen.w));
                    let lit = exp(-cover * 2.2) * (1.0 - here * 0.35);
                    var tone = mix(sky.cloud_dark.rgb, sky.cloud_light.rgb, lit);
                    tone += vec3<f32>(0.75, 0.8, 1.0) * flash * (0.4 + 0.6 * here);
                    let gone = exp(-here * sky.cloud_shape.w * step * 0.06);
                    light += through * (1.0 - gone) * tone;
                    through *= gone;
                    if through < 0.03 {
                        break;
                    }
                }
                t += step;
            }
            // They fade into the haze far away.
            let far = smoothstep(0.015, 0.16, abs(dir.y));
            color = mix(color, color * through + light, far);
        }
    }

    color = mix(color, sky.haze.rgb, sky.haze.a * (1.0 - smoothstep(0.0, 0.3, abs(dir.y))));

#ifndef HIGH_RANGE
    if sky.screen.x > 0.0 {
        var threshold = 0.5;
        if sky.screen.y > 0.5 {
            threshold = bayer4(in.clip_position.xy);
        }
        var srgb = pow(max(color, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
        srgb = floor(srgb * sky.screen.x + threshold) / sky.screen.x;
        color = pow(clamp(srgb, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
    }
#endif
    return vec4<f32>(color, 1.0);
}
