//! The Apartment's code: a test level made like any game using the engine
//! (docs/RULES.md, rule 9). Guide: `docs/manual/Cpp.md`.
//!
//! The classes are C++: one `.h` and `.cpp` per class in this folder, listed in
//! `Game.cpp`, and they show up in the editor under Details > Actor class.
//! This file only hands them to the engine.

use bevy::prelude::*;
use nos_engine::{actor::cpp::NosClass, prelude::*};

extern "C" {
    /// Made by `NOS_GAME_CLASSES` in `Game.cpp`.
    fn nos_game_classes(count: *mut u32) -> *const *const NosClass;
}

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_cpp_game(nos_game_classes);
    }
}
