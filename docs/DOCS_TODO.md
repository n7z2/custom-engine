# Docs to write

The manual, the Blender guide, the README and `docs/CODING.md` wait until the
last roadmap item (rules 8 and 10). Until then each new or changed function, or
change to how models are used, gets one line here, newest last:

`function or type` | file | what it does, in a few words | Unreal / Unity equivalent


`screen.add_effect(camera, shader, weight)` | `crates/ps2_engine/src/actor/group.rs`, `actor.hpp` | runs a game's `.wgsl` over a camera's picture (player's view or placed Camera), after those on it, mixed by weight; until play stops | Unreal `UCameraComponent::AddOrUpdateBlendable` / Unity a full-screen pass (URP Renderer Feature)
`screen.remove_effect(camera, shader)` | `crates/ps2_engine/src/actor/group.rs`, `actor.hpp` | takes a screen effect off | Unreal `UCameraComponent::RemoveBlendable` / Unity disabling the pass
`screen.set_effect_value(camera, shader, name, value)` | `crates/ps2_engine/src/actor/group.rs`, `actor.hpp` | sets an `f32` in the shader's `Settings` | Unreal `UMaterialInstanceDynamic::SetScalarParameterValue` / Unity `Material.SetFloat`
`screen.effect_value(camera, shader, name)` | `crates/ps2_engine/src/actor/group.rs`, `actor.hpp` | a setting as set, else the shader's default | Unreal `UMaterialInstanceDynamic::GetScalarParameterValue` / Unity `Material.GetFloat`
Screen-effect shader files (`ps2::screen_effect` import: `screen_colour`, `screen_texture`, `screen_sampler`, `screen_info`; `struct Settings` at binding 3 with `// = default` and `///` tooltips; `fragment` entry point) | `crates/ps2_engine/src/render/screen_effect.rs`, `screen_effect.wgsl` | how a game writes a post-process shader | Unreal post-process material (SceneTexture:PostProcessInput0, Time, ViewSize) / Unity full-screen shader graph
`ScreenEffects`, `ScreenEffect`, `read_settings`, `EffectSettings`, `EffectShaders` | `crates/ps2_engine/src/render/screen_effect.rs` | a camera's effects as a component; a shader's settings read from its source | Unreal `FPostProcessSettings::WeightedBlendables`, material parameters
