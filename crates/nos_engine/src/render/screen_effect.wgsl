// What a screen effect's shader reads besides its own `Settings` (see
// `screen_effect.rs`): the picture so far and a few numbers about it. A game's
// shader imports it:
//
//   #import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
//   #import nos::screen_effect::{screen_texture, screen_sampler, screen_info}
//
// Unreal: a post-process material's SceneTexture:PostProcessInput0, Time and
// ViewSize nodes.

#define_import_path nos::screen_effect

// The camera's picture as the effects before this one left it.
@group(0) @binding(0) var screen_texture: texture_2d<f32>;
// Smooth (bilinear), clamped at the edges.
@group(0) @binding(1) var screen_sampler: sampler;

struct ScreenInfo {
    // The picture's size in pixels.
    size: vec2<f32>,
    // Seconds, wrapping round after an hour.
    time: f32,
    // Seconds since the last frame.
    delta: f32,
}
@group(0) @binding(2) var<uniform> screen_info: ScreenInfo;

// The picture's colour at `uv` (0 to 1 across and down), each number 0 to 1
// also where the effect before gave more or less (lit per pixel the picture can
// hold that; lit per vertex it's cut off as it's written).
fn screen_colour(uv: vec2<f32>) -> vec4<f32> {
    return saturate(textureSample(screen_texture, screen_sampler, uv));
}
