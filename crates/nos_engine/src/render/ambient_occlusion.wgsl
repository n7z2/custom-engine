// Ambient occlusion, lit per pixel (see `ambient_occlusion.rs`): how much of
// the light that comes from all around reaches each pixel, worked out from what
// the view sees (its depth and its surfaces' flat normals), before surfaces are
// drawn. Two passes: `find` looks around each pixel, `smooth_out` averages what
// it found, leaving out pixels of other surfaces.

#import bevy_render::view::View

// `shader_numbers` in `ambient_occlusion.rs`.
struct Occlusion {
    // How far around a point things darken it, metres.
    radius: f32,
    // 1: as much as is hidden; more, darker; 0, none.
    intensity: f32,
    // Every how many pixels, across and down, is looked around.
    every: u32,
    // How many lines across the screen, and how many steps each way along one.
    lines: u32,
    steps: u32,
    unused_a: u32,
    unused_b: u32,
    unused_c: u32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> occlusion: Occlusion;
@group(0) @binding(2) var depths: texture_depth_2d;
// Which way each pixel's triangle faces, in the world.
@group(0) @binding(3) var normals: texture_2d<f32>;
// `find`'s: how much is hidden (0 to 1) and the depth there.
@group(0) @binding(4) var found_out: texture_storage_2d<rg32float, write>;
// The same, read by `smooth_out`.
@group(0) @binding(5) var found_in: texture_2d<f32>;
// How much of the light from all around arrives, never quite 0: that's a
// picture not drawn yet (`nos_vertex_lit.wgsl`).
@group(0) @binding(6) var arrives: texture_storage_2d<r16float, write>;

const LEAST: f32 = 0.002;
const PI: f32 = 3.14159265;
const HALF_PI: f32 = 1.57079633;

// Where the surface seen at `pixel` (its middle) is, in front of the camera.
fn place_of(pixel: vec2<i32>, depth: f32) -> vec3<f32> {
    let on_screen = (vec2<f32>(pixel) + 0.5) / view.viewport.zw;
    let place = view.view_from_clip * vec4<f32>(on_screen.x * 2.0 - 1.0, 1.0 - on_screen.y * 2.0, depth, 1.0);
    return place.xyz / place.w;
}

fn depth_of(pixel: vec2<i32>) -> f32 {
    return textureLoad(depths, pixel + vec2<i32>(view.viewport.xy), 0);
}

fn normal_of(pixel: vec2<i32>) -> vec3<f32> {
    let packed = textureLoad(normals, pixel + vec2<i32>(view.viewport.xy), 0).xyz;
    return normalize((view.view_from_world * vec4<f32>(packed * 2.0 - 1.0, 0.0)).xyz);
}

// Looks along a few lines across the screen through each pixel, both ways: the
// highest thing met on each side is where the light from that side begins. What
// comes in between, weighed by how squarely it falls on the surface, is what
// arrives (ground-truth ambient occlusion, Jimenez and others 2016). Each pixel
// of a 4 by 4 block looks along other lines and at other distances;
// `smooth_out` puts them together.
@compute @workgroup_size(8, 8)
fn find(@builtin(global_invocation_id) id: vec3<u32>) {
    let texel = vec2<i32>(id.xy);
    let last = vec2<i32>(view.viewport.zw) - 1;
    let pixel = min(texel * i32(occlusion.every), last);
    let depth = depth_of(pixel);
    if depth <= 0.0 {
        // Nothing there but the sky.
        textureStore(found_out, texel, vec4<f32>(0.0));
        return;
    }
    let here = place_of(pixel, depth);
    let facing = normal_of(pixel);
    let is_orthographic = view.clip_from_view[3].w == 1.0;
    let to_view = select(normalize(-here), vec3<f32>(0.0, 0.0, 1.0), is_orthographic);

    // The radius on the screen, pixels.
    let reach = occlusion.radius * pixels_per_metre(here);
    let turned = f32((((texel.x + texel.y) & 3) << 2u) + (texel.x & 3)) / 16.0;
    let moved = (f32((texel.y - texel.x) & 3) + 0.5) / 4.0;
    var arriving = 0.0;
    for (var l = 0u; l < occlusion.lines; l = l + 1u) {
        let angle = (f32(l) + turned) / f32(occlusion.lines) * PI;
        let line = vec2<f32>(cos(angle), sin(angle));
        // The plane through the line and the view, and the surface's normal in
        // it, as an angle from the way to the view.
        let along = vec3<f32>(line, 0.0);
        let sideways = along - to_view * dot(along, to_view);
        let axis = normalize(cross(sideways, to_view));
        let flat = facing - axis * dot(facing, axis);
        let flat_length = max(length(flat), 1e-4);
        let cos_tilt = clamp(dot(flat, to_view) / flat_length, 0.0, 1.0);
        let tilt = sign(dot(sideways, flat)) * acos(cos_tilt);
        // The surface itself is the lowest light can come from, each way.
        let floors = vec2<f32>(cos(tilt + HALF_PI), cos(tilt - HALF_PI));
        var highest = floors;
        for (var s = 0u; s < occlusion.steps; s = s + 1u) {
            // Closer together near the point, where it matters most; never the
            // pixel itself.
            let share = (f32(s) + moved) / f32(occlusion.steps);
            let offset = vec2<i32>(round(vec2<f32>(line.x, -line.y) * (share * share * reach + 1.0)));
            let ahead = height_of(pixel + offset, last, here, to_view, floors.x);
            let behind = height_of(pixel - offset, last, here, to_view, floors.y);
            highest = max(highest, vec2<f32>(ahead, behind));
        }
        let open = vec2<f32>(acos(clamp(highest.x, -1.0, 1.0)), -acos(clamp(highest.y, -1.0, 1.0)));
        let parts = cos_tilt + 2.0 * open * sin(tilt) - cos(2.0 * open - tilt);
        arriving = arriving + flat_length * (parts.x + parts.y) * 0.25;
    }
    arriving = clamp(arriving / f32(occlusion.lines), 0.0, 1.0);
    // So far away that the radius is only a few pixels, nothing can be told.
    let hidden = (1.0 - arriving) * clamp((reach - 2.0) / 4.0, 0.0, 1.0);
    textureStore(found_out, texel, vec4<f32>(hidden, depth, 0.0, 0.0));
}

// How high what's seen at `pixel` stands from `here` (the cosine of its angle to
// the view), sinking to the surface's own (`lowest`) as it gets as far as the
// radius. Past the screen's edge, what's at the edge.
fn height_of(pixel: vec2<i32>, last: vec2<i32>, here: vec3<f32>, to_view: vec3<f32>, lowest: f32) -> f32 {
    let on_screen = clamp(pixel, vec2<i32>(0), last);
    let depth = depth_of(on_screen);
    if depth <= 0.0 {
        return lowest;
    }
    let offset = place_of(on_screen, depth) - here;
    let far = length(offset);
    let close = clamp(1.0 - far / occlusion.radius, 0.0, 1.0);
    return mix(lowest, dot(offset, to_view) / max(far, 1e-5), min(close * 2.0, 1.0));
}

fn pixels_per_metre(place: vec3<f32>) -> f32 {
    let w = dot(vec4<f32>(view.clip_from_view[0].w, view.clip_from_view[1].w, view.clip_from_view[2].w, view.clip_from_view[3].w), vec4<f32>(place, 1.0));
    return view.clip_from_view[1][1] * 0.5 * view.viewport.w / w;
}

// The average of a block of 4 by 4 (its edges shared by halves, so it doesn't
// jump from one pixel to the next), of the pixels on this one's surface only.
@compute @workgroup_size(8, 8)
fn smooth_out(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = vec2<i32>(id.xy);
    let depth = depth_of(pixel);
    if depth <= 0.0 {
        textureStore(arrives, pixel, vec4<f32>(1.0));
        return;
    }
    let here = place_of(pixel, depth);
    let up = normal_of(pixel);
    let every = i32(occlusion.every);
    let size = vec2<i32>(view.viewport.zw);
    let last = (size - 1) / every;
    // Off the surface by more than this: another one.
    let near_enough = 4.0 / pixels_per_metre(here) + 0.002;
    let middle = vec2<f32>(pixel) / f32(every);
    let nearest = vec2<i32>(round(middle));
    var hidden = 0.0;
    var weights = 0.0;
    for (var y = -2; y <= 2; y = y + 1) {
        for (var x = -2; x <= 2; x = x + 1) {
            let texel = nearest + vec2<i32>(x, y);
            if any(texel < vec2<i32>(0)) || any(texel > last) {
                continue;
            }
            let found = textureLoad(found_in, texel, 0).xy;
            if found.y <= 0.0 {
                continue;
            }
            let shares = clamp(vec2<f32>(2.5) - abs(vec2<f32>(texel) - middle), vec2<f32>(0.0), vec2<f32>(1.0));
            let off = abs(dot(place_of(texel * every, found.y) - here, up));
            // A little from the others, for a pixel that has no neighbour on
            // its surface.
            let weight = shares.x * shares.y * (max(1.0 - off / near_enough, 0.0) + 0.0001);
            hidden = hidden + found.x * weight;
            weights = weights + weight;
        }
    }
    let seen = 1.0 - hidden / max(weights, 1e-9);
    textureStore(arrives, pixel, vec4<f32>(max(pow(clamp(seen, 0.0, 1.0), occlusion.intensity), LEAST)));
}
