//! A class made as the editor's Tools > New C++ Class makes it builds at once
//! with CMake, as Build C++ builds it, and Hot Reload brings it in: in a small
//! game of its own (like a new project's), one class on each of the engine's
//! classes. Windows only, as the game is built with Visual C++ (rule 12).
#![cfg(windows)]

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use nos_build_tool::{GameBuild, GameSources, ParentClass};
use nos_engine::{
    actor::{
        cpp::{load_cpp_game_library, reload_cpp_game, CppAppExt, CppReloadOutcome},
        ActorData, ActorRegistry,
    },
    character::Character,
    level::{spawn_object, LevelObjectData, ObjectKind},
    testing::{run, stop, test_app},
    EngineMode,
};

/// A new game's folder: the four lines of CMakeLists.txt, no classes yet.
fn new_game(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let engine = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap();
    let lists = format!(
        "cmake_minimum_required(VERSION 3.20)\nproject({name} CXX)\nset(NOS_ENGINE_DIR \"{}\" CACHE PATH \"The engine's folder\")\n\
         include(\"${{NOS_ENGINE_DIR}}/crates/nos_engine/cmake/NosGame.cmake\")\nnos_add_game({name} src)\n",
        nos_build_tool::cmake_path(engine)
    );
    std::fs::write(dir.join("CMakeLists.txt"), lists).unwrap();
    dir
}

/// Builds the game as the editor's Build C++ does (RelWithDebInfo), its field
/// comments made first with the header tool's library; what it said.
fn build(dir: &Path) -> String {
    let comments = dir.join("comments");
    std::fs::create_dir_all(&comments).unwrap();
    let headers = nos_header_tool::headers_in(dir.join("src")).unwrap();
    nos_header_tool::write_field_comments(&headers, &comments).unwrap();
    let build = GameBuild::new(dir, dir.join("build"), "RelWithDebInfo").set("NOS_FIELD_COMMENTS_DIR", nos_build_tool::cmake_path(&comments));
    nos_build_tool::build_game(&build).unwrap_or_else(|e| panic!("{e}"))
}

fn play(app: &mut App) {
    app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Playing);
    run(app, 0.1);
}

#[test]
fn a_new_class_builds_at_once_and_hot_reload_brings_it_in() {
    let dir = new_game("NewClassGame");
    let sources = GameSources::find(&dir).unwrap();
    let lamp = sources.add_class("Lamp", ParentClass::Actor, &[]).unwrap();
    assert_eq!((lamp.not_listed, lamp.classes_file), (None, dir.join("src/NewClassGame.cpp")), "the game's first classes file");
    let said = build(&dir);
    assert!(!said.contains("warning C"), "no warnings at /W4: {said}");
    let file = dir.join("Binaries/NewClassGame.dll");
    assert_eq!(load_cpp_game_library(&file).unwrap().classes, ["Lamp"]);

    // The editor has it loaded; two more classes are made and built.
    let mut app = test_app(60.0);
    app.load_cpp_game(&file);
    stop(&mut app);
    let taken: Vec<String> = app.world().resource::<ActorRegistry>().0.keys().cloned().collect();
    assert!(sources.check_new_class("Lamp", &taken).is_err(), "not twice");
    for (name, parent) in [("Guard", ParentClass::Pawn), ("Walker", ParentClass::Character)] {
        assert_eq!(sources.add_class(name, parent, &taken).unwrap().not_listed, None);
    }
    let said = build(&dir);
    assert!(!said.contains("warning C"), "no warnings at /W4: {said}");
    let CppReloadOutcome::Reloaded { classes, .. } = reload_cpp_game(app.world_mut(), &file) else { panic!("it loads") };
    assert_eq!(classes, ["Guard", "Lamp", "Walker"]);

    // Placed and played, each is made on its engine class.
    let place = |app: &mut App, class: &str| {
        let data = LevelObjectData::new(class, Transform::IDENTITY, ObjectKind::Empty).with_actor(ActorData::new(class));
        spawn_object(app.world_mut(), &data)
    };
    let placed: Vec<Entity> = ["Lamp", "Guard", "Walker"].iter().map(|class| place(&mut app, class)).collect();
    play(&mut app);
    let is_character = |e: Entity| app.world().get::<Character>(e).is_some();
    assert_eq!(placed.iter().map(|e| is_character(*e)).collect::<Vec<_>>(), [false, false, true], "only the Character walks");
    stop(&mut app);
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
}
