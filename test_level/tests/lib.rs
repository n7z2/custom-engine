//! What the Apartment's tests share: the engine's test functions with the
//! Apartment's project open (`project.ron`, `assets/`, `Binaries/` in
//! `test_level/`), as `--project test_level` opens it. The game itself has no
//! Rust: its classes are C++ in `../src`, built by `../CMakeLists.txt` into
//! `../Binaries/Apartment.dll` (the editor's Build C++, `run.cmd`; for the
//! tests, `build.rs`).

use std::path::{Path, PathBuf};

use bevy::{app::Plugins, prelude::*};
use nos_engine::{actor::cpp::ProjectCppPlugin, project::ProjectSettings};

/// Opens the Apartment's project for this test program; its folder. Each
/// function here does it first: what reads the project must come after.
pub fn open_the_apartment() -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("tests/ is in the game's folder");
    nos_engine::project::open_project(folder).unwrap_or_else(|why| panic!("{why}"))
}

/// The Apartment's C++ classes, as the engine's exes load a project's.
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        open_the_apartment();
        app.add_plugins(ProjectCppPlugin);
    }
}

/// The engine's [`test_app_with`](nos_engine::testing::test_app_with), its
/// files the Apartment's.
pub fn test_app_with<M>(fps: f64, plugins: impl Plugins<M>) -> App {
    open_the_apartment();
    nos_engine::testing::test_app_with(fps, plugins)
}

/// The Apartment's `assets/`.
pub fn asset_root() -> PathBuf {
    open_the_apartment();
    nos_engine::asset_root()
}

/// A level of the Apartment's, by name.
pub fn level_path(name: &str) -> PathBuf {
    open_the_apartment();
    nos_engine::level::level_path(name)
}

/// The Apartment's `project.ron`.
pub fn project_file() -> PathBuf {
    open_the_apartment();
    ProjectSettings::file()
}
