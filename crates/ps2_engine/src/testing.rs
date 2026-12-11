//! Run levels and actors without a window, for `#[test]`s of game code.

use std::time::Duration;

use bevy::{
    app::Plugins,
    input::{
        keyboard::{Key, KeyboardInput},
        ButtonState, InputPlugin,
    },
    prelude::*,
    state::app::StatesPlugin,
    time::TimeUpdateStrategy,
    window::CursorMoved,
};

use crate::{
    actor::ActorPlugin,
    character::CharacterPlugin,
    flashlight::FlashlightPlugin,
    level::{LevelObjectData, ObjectKind, Shape},
    physics::PhysicsPlugin,
    player::PlayerPlugin,
    sound::SoundPlugin,
    render::{Ps2Environment, Ps2Material},
    EngineMode,
};

/// An empty level in Play mode, with physics, characters and actors, where
/// every `update` is exactly one frame at `fps`.
pub fn test_app(fps: f64) -> App {
    test_app_with(fps, |_: &mut App| {})
}

/// [`test_app`] with extra plugins, such as your game's.
pub fn test_app_with<M>(fps: f64, plugins: impl Plugins<M>) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        StatesPlugin,
        InputPlugin,
    ))
    .init_asset::<Mesh>()
    .init_asset::<Image>()
    .init_asset::<Scene>()
    .init_asset::<Ps2Material>()
    .init_resource::<Ps2Environment>()
    .add_event::<CursorMoved>()
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / fps)))
    .insert_state(EngineMode::Playing)
    .add_plugins((ActorPlugin, PhysicsPlugin, CharacterPlugin, PlayerPlugin, FlashlightPlugin))
    .add_plugins(SoundPlugin { silent: true })
    .add_plugins(plugins);
    app.finish();
    app.cleanup();
    app
}

/// A 40 m floor at height 0.
pub fn floor() -> LevelObjectData {
    solid(Shape::Plane { size: [40.0; 2], subdivisions: 9 }, Transform::IDENTITY)
}

/// A plain solid shape.
pub fn solid(shape: Shape, transform: Transform) -> LevelObjectData {
    let kind = ObjectKind::Primitive {
        shape,
        color: [1.0; 4],
        texture: None,
        vertex_color_is_lighting: true,
        glow: false,
    };
    LevelObjectData::new("Solid", transform, kind)
}

/// Runs for this long, for an app made with 60 fps.
pub fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * 60.0) as u32 {
        app.update();
    }
}

/// Presses Stop.
pub fn stop(app: &mut App) {
    app.world_mut()
        .resource_mut::<NextState<EngineMode>>()
        .set(EngineMode::Editing);
    app.update();
}

/// Presses or releases a key.
pub fn key(app: &mut App, key_code: KeyCode, state: ButtonState) {
    app.world_mut().send_event(KeyboardInput {
        key_code,
        logical_key: Key::Dead(None),
        state,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
}
