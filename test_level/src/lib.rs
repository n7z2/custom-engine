//! The Apartment's code: a test level made like any game using the engine
//! (docs/RULES.md, rule 9). Guide: `docs/manual/Cpp.md`.
//!
//! The classes are C++: one `.h` and `.cpp` per class in this folder, listed in
//! `Game.cpp`, built by `CMakeLists.txt` into `Binaries/Apartment.dll` (from
//! Visual Studio, CMake, or `cargo build`, whose `build.rs` runs the same), and
//! they show up in the editor under Details > Actor class. This file only has
//! the engine load them.

use bevy::prelude::*;
use nos_engine::actor::cpp::{cpp_game_file, CppAppExt};

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.load_cpp_game(cpp_game_file("Apartment"));
    }
}
