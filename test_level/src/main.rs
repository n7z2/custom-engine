//! The game on its own, without the editor, straight into Play mode: a window,
//! drawn at the window's size times the render scale.
//!
//!     cargo run --bin apartment [-- --level test_level/assets/levels/Other.level.ron]
//!
//! The window follows the player's settings (`project.ron`'s `screen` section,
//! with the player's own file over it: Alt+Enter, F10 and F11 in the Apartment).
//! `--window 1280x720` opens a window that size in pixels; `--user-settings
//! file.ron` uses another player's file; `--screenshot out.png [--frames N]`
//! saves the window at frame N and quits.

use bevy::prelude::*;
use ps2_engine::prelude::*;

fn main() {
    App::new()
        .add_plugins(default_plugins("Apartment"))
        .add_plugins((
            Ps2EnginePlugin {
                start_mode: EngineMode::Playing,
            },
            Ps2PresentPlugin,
            DemoPlugin,
            test_level::GamePlugin,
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
    let args: Vec<String> = std::env::args().collect();
    match args.iter().position(|a| a == "--level").and_then(|i| args.get(i + 1)) {
        Some(path) => {
            levels.write(LevelCommand::Load(path.into()));
        }
        None => {
            levels.write(LevelCommand::Load(level_path("Apartment")));
        }
    }
}
