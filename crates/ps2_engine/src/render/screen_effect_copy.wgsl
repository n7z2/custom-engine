// The picture as it is: drawn first under an effect with a weight below 1, so
// the effect is mixed over it.

#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import ps2::screen_effect::screen_colour

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    return screen_colour(in.uv);
}
