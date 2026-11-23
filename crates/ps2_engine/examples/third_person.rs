//! Standalone game build (no editor): the demo level in play mode,
//! rendered at 640x448 and shown full screen.
//!
//!     cargo run -p ps2_engine --example third_person
//!
//! WASD move, Shift run, mouse look, V toggles first/third person.

use bevy::prelude::*;
use ps2_engine::prelude::*;

fn main() {
    App::new()
        .add_plugins(default_plugins("PS2 Engine - Third Person Demo"))
        .add_plugins((
            Ps2EnginePlugin {
                start_mode: EngineMode::Playing,
            },
            Ps2PresentPlugin,
            DemoPlugin,
        ))
        .add_systems(Startup, setup)
        .run();
}

fn setup(
    mut commands: Commands,
    target: Res<Ps2RenderTarget>,
    env: Res<Ps2Environment>,
    mut levels: EventWriter<LevelCommand>,
) {
    commands.spawn((Name::new("Game Camera"), ps2_camera(&target, &env), PlayerCamera));
    // Play a saved level if one is given: `-- --level assets/levels/x.level.ron`
    let args: Vec<String> = std::env::args().collect();
    match args.iter().position(|a| a == "--level").and_then(|i| args.get(i + 1)) {
        Some(path) => {
            levels.write(LevelCommand::Load(path.into()));
        }
        None => spawn_demo_level(&mut levels),
    }
}
