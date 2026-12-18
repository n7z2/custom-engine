// The soft-edged shadows of a light with a Bulb size (`light_settings.rs`), lit
// per pixel: sharp where they touch what casts them, the more blurred the further
// from it, as a real lamp's are (Unreal: a light's Source Radius).
//
// The usual way (percentage-closer soft shadows), from the light's one shadow map:
// look around this place for what's in the light's way, take how far that is from
// the light and from here as how wide the edge is, then look again over as much.
// Bevy has the same (`experimental_pbr_pcss`), but for sizes in no unit and grainy
// without temporal anti-aliasing (`light_settings.rs`); ours are in metres, and
// look along the surface, so it doesn't shadow itself however far around is looked.
//
// Recheck `stored_distance` and the spot light's turn when Bevy is upgraded: they're
// its `fetch_point_shadow` and `fetch_spot_shadow`.

#define_import_path nos::soft_shadows

#import bevy_pbr::{
    mesh_view_bindings::{clusterable_objects, lights, point_shadow_textures, directional_shadow_textures},
    shadow_sampling::{sample_shadow_cubemap_hardware, sample_shadow_map_hardware},
}

// How many places are looked at for what's in the way, and then for the shadow.
const LOOKS: u32 = 12u;
const TAPS: u32 = 16u;
// The least blur, as a share of the distance from the light: every other light's
// (Bevy's POINT_SHADOW_SCALE).
const LEAST_BLUR: f32 = 0.003;

// One of `count` places spread evenly over a disc, `turn`ed around its middle.
fn on_disc(index: u32, count: u32, turn: f32) -> vec2<f32> {
    let angle = f32(index) * 2.3999632 + turn;
    return sqrt((f32(index) + 0.5) / f32(count)) * vec2<f32>(cos(angle), sin(angle));
}

// Two ways across `way`, and across each other.
fn across(way: vec3<f32>) -> mat2x3<f32> {
    let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(way.y) > 0.9);
    let side = normalize(cross(up, way));
    return mat2x3<f32>(side, cross(way, side));
}

// How far around `distance` from the light is looked for what's in its way: for
// what's more than a third of the way from the light.
fn looked_around(bulb: f32, distance: f32) -> f32 {
    return min(2.0 * bulb, 0.5 * distance);
}

// How wide the shadow's edge is, its blocker `share` of the way from the light.
fn edge_width(bulb: f32, share: f32, distance: f32, around: f32) -> f32 {
    return clamp(bulb * (1.0 - share) / max(share, 0.01), LEAST_BLUR * distance, max(around, LEAST_BLUR * distance));
}

// How far along `way` (from the light, beside `at`) the surface through `at` facing
// `n` is, as a share of it: nearer where it slopes towards the light. Never further
// than as far as `at` is: what's behind `at` isn't in its light's way.
fn to_surface(way: vec3<f32>, at: vec3<f32>, n: vec3<f32>) -> f32 {
    let straight = dot(at, n);
    let beside = dot(way, n);
    if straight * beside <= 0.0 || abs(beside) <= abs(straight) {
        return 1.0;
    }
    return straight / beside;
}

fn furthest_axis(way: vec3<f32>) -> f32 {
    let size = abs(way);
    return max(size.x, max(size.y, size.z));
}

// How much of point light `light_id`'s light arrives at `position`, 0 to 1, on a
// surface facing `n`, with a bulb reaching `bulb` metres from its middle. `turn`: an
// angle, another for each pixel nearby. Any sampler will do for `reader`: it reads
// the map's one level, and it's only compared with.
fn soft_point_shadow(light_id: u32, position: vec3<f32>, n: vec3<f32>, bulb: f32, turn: f32, reader: sampler) -> f32 {
    let light = &clusterable_objects.data[light_id];
    let to_light = (*light).position_radius.xyz - position;
    // Offset as Bevy's are.
    let at = n * ((*light).shadow_normal_bias * furthest_axis(to_light)) + normalize(to_light) * (*light).shadow_depth_bias - to_light;
    let distance = length(at);
    let sides = across(at / distance);
    let around = looked_around(bulb, distance);
    // A cube map's way is left-handed.
    let flip = vec3<f32>(1.0, 1.0, -1.0);
    // The projection's numbers, as Bevy packs them.
    let packed = (*light).light_custom_data;

    var blockers = 0.0;
    var share = 0.0;
    for (var i = 0u; i < LOOKS; i = i + 1u) {
        let way = at + sides * (on_disc(i, LOOKS, turn) * around);
        let stored = textureSampleLevel(point_shadow_textures, reader, way * flip, i32(light_id), 0u);
        // Along the axis the way goes most along, as the map keeps it.
        let stored_distance = (packed.z - stored * packed.w) / (packed.x - stored * packed.y);
        let of_way = stored_distance / furthest_axis(way);
        // Nothing stored (0) is endlessly far.
        if stored > 0.0 && of_way < to_surface(way, at, n) {
            blockers = blockers + 1.0;
            share = share + of_way;
        }
    }
    if blockers == 0.0 {
        return 1.0;
    }
    if blockers == f32(LOOKS) {
        return 0.0;
    }

    let width = edge_width(bulb, share / blockers, distance, around);
    var lit = 0.0;
    for (var i = 0u; i < TAPS; i = i + 1u) {
        let way = at + sides * (on_disc(i, TAPS, turn) * width);
        let along = furthest_axis(way) * to_surface(way, at, n);
        let depth = (packed.z - along * packed.x) / (packed.w - along * packed.y);
        lit = lit + sample_shadow_cubemap_hardware(way * flip, depth, light_id);
    }
    return lit / f32(TAPS);
}

// As `soft_point_shadow`, of a spot light shining `direction`.
fn soft_spot_shadow(light_id: u32, position: vec3<f32>, n: vec3<f32>, direction: vec3<f32>, bulb: f32, turn: f32) -> f32 {
    let light = &clusterable_objects.data[light_id];
    let to_light = (*light).position_radius.xyz - position;
    let back = -direction;
    // Offset as Bevy's are.
    let offset = n * ((*light).shadow_normal_bias * dot(back, to_light)) + normalize(to_light) * (*light).shadow_depth_bias - to_light;
    // From the world to the light's view, as Bevy's `spot_light_view_matrix`.
    let sign = select(-1.0, 1.0, back.z >= 0.0);
    let a = -1.0 / (back.z + sign);
    let b = back.x * back.y * a;
    let up = vec3<f32>(1.0 + sign * back.x * back.x * a, sign * b, -sign * back.x);
    let right = vec3<f32>(-b, -sign - back.y * back.y * a, back.y);
    let turned = mat3x3<f32>(right, up, back);
    let at = offset * turned;
    let facing = n * turned;
    let distance = max(-at.z, 0.0001);
    let around = looked_around(bulb, distance);
    let layer = i32(light_id) + lights.spot_light_shadowmap_offset;
    let pixels = vec2<f32>(textureDimensions(directional_shadow_textures));
    // From a place in the light's view, a share of how far it is, to one in its map.
    let to_map = vec2<f32>(0.5, -0.5) / ((*light).spot_light_tan_angle * distance);

    var blockers = 0.0;
    var share = 0.0;
    for (var i = 0u; i < LOOKS; i = i + 1u) {
        let way = at + vec3<f32>(on_disc(i, LOOKS, turn) * around, 0.0);
        let uv = clamp(way.xy * to_map + 0.5, vec2<f32>(0.0), vec2<f32>(0.99999));
        let stored = textureLoad(directional_shadow_textures, vec2<i32>(uv * pixels), layer, 0);
        let of_way = (*light).shadow_map_near_z / (max(stored, 1e-6) * distance);
        if stored > 0.0 && of_way < to_surface(way, at, facing) {
            blockers = blockers + 1.0;
            share = share + of_way;
        }
    }
    if blockers == 0.0 {
        return 1.0;
    }
    if blockers == f32(LOOKS) {
        return 0.0;
    }

    let width = edge_width(bulb, share / blockers, distance, around);
    var lit = 0.0;
    for (var i = 0u; i < TAPS; i = i + 1u) {
        let way = at + vec3<f32>(on_disc(i, TAPS, turn) * width, 0.0);
        let depth = (*light).shadow_map_near_z / (distance * to_surface(way, at, facing));
        lit = lit + sample_shadow_map_hardware(way.xy * to_map + 0.5, depth, layer);
    }
    return lit / f32(TAPS);
}
