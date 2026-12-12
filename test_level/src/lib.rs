//! The Apartment's code: a test level made like any game using the engine
//! (docs/RULES.md, rule 9). Guide: `docs/manual/Cpp.md`.
//!
//! The classes are C++: one `.h` and `.cpp` per class in this folder, listed in
//! `Game.cpp`, and they show up in the editor under Details > Actor class.
//! This file only hands them to the engine.

use bevy::prelude::*;
use ps2_engine::{actor::cpp::Ps2Class, prelude::*};

extern "C" {
    /// Made by `PS2_GAME_CLASSES` in `Game.cpp`.
    fn ps2_game_classes(count: *mut u32) -> *const *const Ps2Class;
}

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_cpp_game(ps2_game_classes);
    }
}
