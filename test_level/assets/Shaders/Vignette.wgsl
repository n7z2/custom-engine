// The Apartment's storage room look, as a screen effect (a post-process
// material in Unreal): darker edges and a little less colour, so the room the
// CCTV watches feels closer. Put on the Post Process Volume over the storage
// room in the level, at a low weight, fading in at its doorway.

#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import ps2::screen_effect::screen_colour

struct Settings {
    /// How dark the edges get, 0 (not at all) to 1 (black corners).
    strength: f32, // = 0.5
    /// How much colour is taken out, 0 (none) to 1 (black and white).
    desaturate: f32, // = 0.3
    /// The colour the edges go to (black for plain darkening).
    edge_colour: vec3<f32>, // colour = 0, 0, 0
    /// Where the clear middle is, 0 to 1 across and down the picture.
    centre: vec2<f32>, // = 0.5, 0.5
}
@group(0) @binding(3) var<uniform> settings: Settings;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    var c = screen_colour(in.uv).rgb;
    let grey = dot(c, vec3(0.299, 0.587, 0.114));
    c = mix(c, vec3(grey), clamp(settings.desaturate, 0.0, 1.0));
    // 0 in the middle, 1 in the corners.
    let edge = length(in.uv - settings.centre) / 0.7071;
    c = mix(c, settings.edge_colour, clamp(settings.strength, 0.0, 1.0) * smoothstep(0.35, 1.0, edge));
    return vec4(c, 1.0);
}
