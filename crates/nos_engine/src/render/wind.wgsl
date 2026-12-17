// How the wind moves a surface (`wind.rs`): one place for every shader that
// draws it, the picture's (`nos_vertex_lit.wgsl`) and the one for shadow maps and
// the depth ambient occlusion looks at (`nos_cutout_shadow.wgsl`). They must move
// it alike to the last bit, or it'd have holes and stray shadows.
//
// The movement is of the place a corner has at rest, in the world, so corners at
// the same place (a twig's end and the leaf on it) stay together.

#define_import_path nos::wind

// `numbers` in `wind.rs`, the same for all surfaces; written once a frame.
struct Wind {
    // Unit vector along x and z.
    towards: vec2<f32>,
    // 0 for none.
    strength: f32,
    // Seconds, back to 0 after an hour. Speeds are whole swings an hour, so
    // nothing jumps then.
    clock: f32,
    // How far gusts have come, in patches of them.
    travelled: vec2<f32>,
    unused: vec2<f32>,
};

@group(2) @binding(111) var<storage, read> wind: Wind;

// Metres across a patch of gusts. As `GUST_SIZE` in `wind.rs`.
const GUST_SIZE: f32 = 7.0;
// The least it leans, as a share of the strongest gust.
const LEAST_GUST: f32 = 0.35;
// How much of it swings back and forth; the rest is leaning.
const SWING: f32 = 0.3;
const TURN: f32 = 6.2831853;

// A number from 0 to 1 for a place on a grid, the same after every 256.
fn at_corner(corner: vec2<i32>) -> f32 {
    let mixed = (u32(corner.x & 255) * 374761393u) ^ (u32(corner.y & 255) * 668265263u);
    let more = (mixed ^ (mixed >> 13u)) * 1274126177u;
    return f32((more ^ (more >> 16u)) & 0xffffu) / 65535.0;
}

// 0 to 1, going up and down smoothly about every 1 of `at`.
fn patches(at: vec2<f32>) -> f32 {
    let corner = vec2<i32>(floor(at));
    let part = fract(at);
    let s = part * part * (3.0 - 2.0 * part);
    let near = mix(at_corner(corner), at_corner(corner + vec2<i32>(1, 0)), s.x);
    let far = mix(at_corner(corner + vec2<i32>(0, 1)), at_corner(corner + vec2<i32>(1, 1)), s.x);
    return mix(near, far, s.y);
}

// Where the wind has moved a corner that's at `rest` in the world.
// `sway`: x how far, y swings a second, z how high its top is above what holds
// it, w 1 for a copy, which is held at its own origin and scaled by itself.
// `held`: xyz where everything else is held. `painted`: how much of the way it
// goes, 0 to 1; below 0 it's by height.
fn swayed(rest: vec3<f32>, sway: vec4<f32>, held: vec4<f32>, world_from_local: mat4x4<f32>, painted: f32) -> vec3<f32> {
    if wind.strength <= 0.0 {
        return rest;
    }
    var origin = held.xyz;
    var scale = 1.0;
    if sway.w > 0.5 {
        origin = world_from_local[3].xyz;
        scale = max(max(length(world_from_local[0].xyz), length(world_from_local[1].xyz)), length(world_from_local[2].xyz));
    }
    let height = max(rest.y - origin.y, 0.0);
    var share = painted;
    if painted < 0.0 {
        // Like a stem: bent more the higher up.
        let up = min(height / max(sway.z * scale, 0.0001), 1.0);
        share = up * up;
    }
    if share <= 0.0 {
        return rest;
    }
    // Gusts roll along with the wind; neighbours swing out of step, and so do
    // places far apart on one big thing.
    let gust = LEAST_GUST + (1.0 - LEAST_GUST) * patches(rest.xz / GUST_SIZE - wind.travelled);
    let own = 2.0 * patches(origin.xz * 2.5) + dot(rest.xz, vec2<f32>(0.15, 0.11));
    let turn = TURN * fract(fract(wind.clock * sway.y) + own);
    let swing = 0.75 * sin(turn) + 0.25 * sin(2.0 * turn + 1.7);
    let far = sway.x * scale * share * wind.strength * gust;
    let along = far * (1.0 - SWING + SWING * swing);
    let across = far * 0.2 * cos(turn);
    var offset = wind.towards * along + vec2<f32>(-wind.towards.y, wind.towards.x) * across;
    var down = 0.0;
    if painted < 0.0 {
        // Bent over, not stretched, and never down to the ground.
        let away = length(offset);
        let most = 0.8 * height;
        if away > most {
            offset = offset * (most / away);
        }
        let reached = min(away, most);
        down = height - sqrt(height * height - reached * reached);
    }
    return rest + vec3<f32>(offset.x, -down, offset.y);
}
