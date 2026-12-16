//! The game on its own, without the editor, straight into Play mode: a window
//! named after the game, drawn at the window's size times the render scale, on
//! the project's start level (`project.ron`, Project Settings > Levels in the
//! editor).
//!
//!     cargo run --bin apartment [-- --level test_level/assets/levels/Other.level.ron]
//!
//! The window follows the player's settings (`project.ron`'s `screen` section,
//! with the player's own file over it: Alt+Enter, F10 and F11 in the Apartment).
//! `--window 1280x720` opens a window that size in pixels; `--user-settings
//! file.ron` uses another player's file; `--screenshot out.png [--frames N]`
//! saves the window at frame N and quits.

use bevy::prelude::*;
use ps2_engine::{prelude::*, project::ProjectSettings};

fn main() {
    // Project Settings > Description: the window's title.
    let project = ProjectSettings::load(&ProjectSettings::file());
    App::new()
        .add_plugins(default_plugins(&project.name()))
        .insert_resource(project)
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

fn setup(mut commands: Commands, target: Res<Ps2RenderTarget>, env: Res<Ps2Environment>) {
    commands.spawn((Name::new("Game Camera"), ps2_camera(&target, &env), PlayerCamera));
}
