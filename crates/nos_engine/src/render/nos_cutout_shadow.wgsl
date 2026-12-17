// The shadow of a cut-out (a masked `NosMaterial`: leaves, a fence, a torn
// curtain) when lit per pixel: Bevy draws shadow maps with its own vertex
// shader and, for surfaces that may leave holes, this fragment shader, which
// leaves out what the surface itself leaves out (`nos_vertex_lit.wgsl`'s
// FLAG_ALPHA_MASK: its texture's alpha times its colour's and its vertex
// colour's below one half), so light passes through the holes. Solid surfaces
// don't run it (only when Bevy must write the depth itself, for the sun's
// shadow on graphics cards that can't keep it).
//
// The same before a view with ambient occlusion is drawn (`ambient_occlusion.rs`):
// its depth, and for every solid surface (NORMAL_PREPASS) which way it faces.

#import bevy_pbr::prepass_io::{VertexOutput, FragmentOutput}
#import bevy_render::globals::Globals

const FLAG_ALPHA_MASK: u32 = 4u;

// Must match `nos_vertex_lit.wgsl`'s (a test checks).
struct NosMaterial {
    base_color: vec4<f32>,
    // Lit per pixel: x roughness, y metalness, z the share of each point light
    // bounced back from the room.
    surface: vec4<f32>,
    ambient: vec4<f32>,
    // xyz: unit vector pointing TOWARDS the sun
    sun_dir: vec4<f32>,
    sun_color: vec4<f32>,
    fog_color: vec4<f32>,
    // x: start, y: end, z: enabled (0/1)
    fog_params: vec4<f32>,
    // xy: how often the texture repeats, zw: how far it moves per second
    tiling: vec4<f32>,
    // xyz: world position, w: range
    point_pos: array<vec4<f32>, 8>,
    // rgb: colour * intensity
    point_color: array<vec4<f32>, 8>,
    // xyz: from the middle of a tube light to its end
    point_axis: array<vec4<f32>, 8>,
    // xyz: direction a spot light shines, w: cosine of its edge, below -1 for none
    point_dir: array<vec4<f32>, 8>,
    // xyz: world position, w: range
    spot_pos: vec4<f32>,
    // xyz: direction it shines, w: cosine of the cone's edge
    spot_dir: vec4<f32>,
    spot_color: vec4<f32>,
    light_count: u32,
    flags: u32,
    color_levels: f32,
    dither: f32,
    // Texture layers: xy how often each repeats, z 1 if it has a texture
    layer_tiling: array<vec4<f32>, 3>,
};

@group(2) @binding(100) var<uniform> material: NosMaterial;
@group(2) @binding(101) var base_texture: texture_2d<f32>;
@group(2) @binding(102) var base_sampler: sampler;
// The prepass's own place for them (the main pass has them at 11).
@group(0) @binding(1) var<uniform> globals: Globals;

// Whether the surface is there at this pixel, as the main pass draws it.
fn solid_here(in: VertexOutput) -> bool {
    if (material.flags & FLAG_ALPHA_MASK) == 0u {
        return true;
    }
    var uv = vec2<f32>(0.0);
#ifdef VERTEX_UVS_A
    uv = in.uv * material.tiling.xy + fract(material.tiling.zw * globals.time);
#endif
    var alpha = textureSample(base_texture, base_sampler, uv).a * material.base_color.a;
#ifdef VERTEX_COLORS
    alpha = alpha * in.color.a;
#endif
    return alpha >= 0.5;
}

#ifdef VISIBILITY_RANGE_DITHER
// As `nos_vertex_lit.wgsl`'s (a test checks).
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
#endif

#ifdef PREPASS_FRAGMENT
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
#ifdef NORMAL_PREPASS
    // The triangle's own way, not the smoothed one: ambient occlusion looks at
    // the shape as it is, and a low-poly one's smoothed normals would darken it
    // in the middle of its faces. Towards the view, as screens count down.
    let facing = normalize(cross(dpdy(in.world_position.xyz), dpdx(in.world_position.xyz)));
#endif
#ifdef MAY_DISCARD
    if !solid_here(in) {
        discard;
    }
#endif
#ifdef VISIBILITY_RANGE_DITHER
    // Fading out with distance: where the surface isn't drawn.
    if f32(in.visibility_range_dither) > bayer4(in.position.xy) * 16.0 {
        discard;
    }
#endif
    var out: FragmentOutput;
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.frag_depth = in.unclipped_depth;
#endif
#ifdef NORMAL_PREPASS
    out.normal = vec4<f32>(facing * 0.5 + vec3<f32>(0.5), 1.0);
#endif
    return out;
}
#else
@fragment
fn fragment(in: VertexOutput) {
#ifdef MAY_DISCARD
    if !solid_here(in) {
        discard;
    }
#endif
}
#endif
