// PS2-style vertex lit material.
//
// * All lighting is evaluated PER VERTEX and Gouraud-interpolated, like the
//   PS2's fixed function style pipelines (VU1 lighting).
// * Vertex colours (COLOR_0) hold BAKED lighting (from Blender or the
//   in-engine baker). Dynamic point lights are added on top.
// * Fog is per vertex, as on the GS.
// * Output is quantised to `color_levels` per channel (31 = 16-bit RGB555
//   framebuffer) with a 4x4 ordered (Bayer) dither.

#import bevy_pbr::{
    mesh_functions,
    forward_io::Vertex,
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
}

#ifdef SKINNED
#import bevy_pbr::skinning
#endif

const FLAG_UNLIT: u32 = 1u;
const FLAG_VCOL_IS_LIGHTING: u32 = 2u;
const FLAG_ALPHA_MASK: u32 = 4u;

struct Ps2Material {
    base_color: vec4<f32>,
    ambient: vec4<f32>,
    // xyz: unit vector pointing TOWARDS the sun
    sun_dir: vec4<f32>,
    sun_color: vec4<f32>,
    fog_color: vec4<f32>,
    // x: start, y: end, z: enabled (0/1)
    fog_params: vec4<f32>,
    // xyz: world position, w: range
    point_pos: array<vec4<f32>, 8>,
    // rgb: colour * intensity
    point_color: array<vec4<f32>, 8>,
    light_count: u32,
    flags: u32,
    color_levels: f32,
    dither: f32,
};

@group(2) @binding(0) var<uniform> material: Ps2Material;
@group(2) @binding(1) var base_texture: texture_2d<f32>;
@group(2) @binding(2) var base_sampler: sampler;

struct Ps2VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) light: vec4<f32>,
    @location(2) fog: f32,
};

@vertex
fn vertex(vertex: Vertex) -> Ps2VertexOutput {
    var out: Ps2VertexOutput;

#ifdef SKINNED
    let world_from_local = skinning::skin_model(vertex.joint_indices, vertex.joint_weights, vertex.instance_index);
#else
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
#endif

    let world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    out.clip_position = position_world_to_clip(world_position.xyz);

#ifdef VERTEX_UVS_A
    out.uv = vertex.uv;
#else
    out.uv = vec2<f32>(0.0, 0.0);
#endif

    var normal = vec3<f32>(0.0, 1.0, 0.0);
#ifdef VERTEX_NORMALS
#ifdef SKINNED
    normal = skinning::skin_normals(world_from_local, vertex.normal);
#else
    normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex.instance_index);
#endif
#endif
    let n = normalize(normal);

    var vcol = vec4<f32>(1.0, 1.0, 1.0, 1.0);
#ifdef VERTEX_COLORS
    vcol = vertex.color;
#endif

    var light = vcol.rgb;
    if (material.flags & FLAG_UNLIT) == 0u {
        // Static / "sky" light: ambient + sun.
        var static_light = material.ambient.rgb
            + material.sun_color.rgb * max(dot(n, material.sun_dir.xyz), 0.0);
#ifdef VERTEX_COLORS
        if (material.flags & FLAG_VCOL_IS_LIGHTING) != 0u {
            // Baked lighting replaces ambient + sun.
            static_light = vcol.rgb;
        } else {
            static_light = static_light * vcol.rgb;
        }
#endif
        // Dynamic point lights.
        var dynamic_light = vec3<f32>(0.0, 0.0, 0.0);
        for (var i = 0u; i < material.light_count; i = i + 1u) {
            let to_light = material.point_pos[i].xyz - world_position.xyz;
            let dist = length(to_light);
            let range = max(material.point_pos[i].w, 0.001);
            let atten = clamp(1.0 - dist / range, 0.0, 1.0);
            let ndl = max(dot(n, to_light / max(dist, 0.0001)), 0.0);
            dynamic_light = dynamic_light + material.point_color[i].rgb * ndl * atten * atten;
        }
        // PS2 vertex colours are 2x overbright (0x80 == 1.0), so allow up to 2.
        light = min(static_light + dynamic_light, vec3<f32>(2.0, 2.0, 2.0));
    }
    out.light = vec4<f32>(light, vcol.a);

    // Per-vertex linear fog.
    out.fog = 0.0;
    if material.fog_params.z > 0.5 {
        let d = distance(world_position.xyz, view.world_position);
        let span = max(material.fog_params.y - material.fog_params.x, 0.001);
        out.fog = clamp((d - material.fog_params.x) / span, 0.0, 1.0);
    }
    return out;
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

@fragment
fn fragment(in: Ps2VertexOutput) -> @location(0) vec4<f32> {
    let tex = textureSample(base_texture, base_sampler, in.uv);
    var color = tex * material.base_color;
    color = vec4<f32>(color.rgb * in.light.rgb, color.a * in.light.a);

    if (material.flags & FLAG_ALPHA_MASK) != 0u && color.a < 0.5 {
        discard;
    }

    color = vec4<f32>(mix(color.rgb, material.fog_color.rgb, in.fog), color.a);

    if material.color_levels > 0.0 {
        var threshold = 0.5;
        if material.dither > 0.5 {
            threshold = bayer4(in.clip_position.xy);
        }
        // Quantise in (approximate) sRGB space so dark tones band like the
        // real hardware rather than crushing to black.
        var srgb = pow(max(color.rgb, vec3<f32>(0.0, 0.0, 0.0)), vec3<f32>(1.0 / 2.2));
        srgb = floor(srgb * material.color_levels + threshold) / material.color_levels;
        color = vec4<f32>(pow(clamp(srgb, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2)), color.a);
    }
    return color;
}
