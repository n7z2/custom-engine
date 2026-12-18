//! A game's C++ as a library of its own: the Apartment's, built by CMake as any
//! game's is, and the libraries build.rs makes from tests/dll/GameProbe.cpp in
//! other ways (a debug build, an older API, a class that throws, one needing a
//! DLL beside it or one that's gone). Windows only,
//! as the probes are built with Visual C++ (rule 12).
#![cfg(windows)]

use std::path::PathBuf;

use bevy::prelude::*;
use nos_engine::{
    actor::{
        cpp::{cpp_game_file, load_cpp_game_library, CppAppExt, CppBuild, CppGameLibraries},
        ActorData, ActorRegistry,
    },
    level::{spawn_object, LevelObjectData, ObjectKind},
    testing::{run, test_app, test_app_with},
};
use test_level::GamePlugin;

extern "C" {
    /// The test-only C++ classes in tests/cpp/Thrower.cpp.
    fn thrower_test_classes(count: *mut u32) -> *const *const nos_engine::actor::cpp::NosClass;
}

fn probe(name: &str) -> PathBuf {
    PathBuf::from(env!("NOS_TEST_LIBRARIES")).join(format!("{name}.dll"))
}

#[test]
fn the_apartment_is_a_library_of_its_own() {
    let game = load_cpp_game_library(&cpp_game_file("Apartment")).unwrap();
    assert!(game.file.ends_with("Binaries/Apartment.dll"), "{}", game.file.display());
    let expected = [
        "Camcorder", "CctvOverlay", "Door", "EventZone", "Flashlight", "Hands", "Keypad", "NightPassing", "Notice",
        "PlayerCharacter", "RoomSwitch", "ScreenOptions", "Stalker",
    ];
    assert_eq!(game.classes, expected);
    // Whichever build was made last (cargo's RelWithDebInfo, or Visual Studio's
    // Debug): the tests have debug checks, so no note either way.
    assert_eq!(game.note, None);

    // The editor and the game load it with the game's plugin: its classes are
    // there, with their tooltips from the headers' comments, and nothing's wrong.
    let app = test_app_with(60.0, GamePlugin);
    let libraries = &app.world().resource::<CppGameLibraries>().0;
    assert!(matches!(libraries.as_slice(), [Ok(_)]), "{libraries:?}");
    let registry = app.world().resource::<ActorRegistry>();
    assert!(expected.iter().all(|class| registry.0.contains_key(*class)));
    assert_eq!(registry.0["Door"].info["angle"].tooltip, "Degrees it opens.", "Door.h's comment");
}

#[test]
fn a_game_library_built_otherwise_loads_or_says_why() {
    let release = load_cpp_game_library(&probe("GameProbe")).unwrap();
    assert_eq!((release.classes.as_slice(), release.build), (&["Probe".to_string()][..], CppBuild::Release));

    // A debug build loads (the tests are built with debug checks, so no note).
    let debug = load_cpp_game_library(&probe("GameProbeDebug")).unwrap();
    assert_eq!((debug.classes.as_slice(), debug.build, debug.note), (&["Probe".to_string()][..], CppBuild::Debug, None));

    let old = load_cpp_game_library(&probe("GameProbeOld")).unwrap_err();
    assert!(old.message.starts_with("it was built for engine API 1, and this engine's is"), "{old}");

    let throws = load_cpp_game_library(&probe("GameProbeThrows")).unwrap_err();
    assert_eq!(throws.message, "a C++ exception while making its classes: Probe: no fields today");

    // A DLL it needs is looked for beside the original, in its Binaries/ (the
    // copy that's loaded is elsewhere); one that isn't anywhere is said.
    let needs = load_cpp_game_library(&probe("GameProbeNeeds")).unwrap();
    assert_eq!(needs.classes, ["Probe"]);
    let orphan = load_cpp_game_library(&probe("GameProbeOrphan")).unwrap_err();
    assert!(orphan.message.starts_with("a DLL it needs wasn't found. One the game ships goes in Binaries/"), "{orphan}");

    // In an app: logged and kept for the editor, the app goes on without it.
    let mut app = test_app(60.0);
    app.load_cpp_game(probe("GameProbeOld")).load_cpp_game(probe("Nothing"));
    let libraries = &app.world().resource::<CppGameLibraries>().0;
    assert!(matches!(libraries.as_slice(), [Err(_), Err(_)]), "{libraries:?}");
    assert!(libraries[1].as_ref().unwrap_err().message.contains("isn't there"));
    assert!(!app.world().resource::<ActorRegistry>().0.contains_key("Probe"));
}

#[test]
fn a_class_whose_constructor_throws_is_left_out() {
    let mut app = test_app(60.0);
    app.add_cpp_game(thrower_test_classes);
    let registry = &app.world().resource::<ActorRegistry>().0;
    assert!(!registry.contains_key("Thrower"), "left out");
    assert!(registry.contains_key("Steady"), "the class beside it is there");
    let steady = LevelObjectData::new("Steady", Transform::IDENTITY, ObjectKind::Empty)
        .with_actor(ActorData::new("Steady"));
    spawn_object(app.world_mut(), &steady);
    run(&mut app, 0.1);
}
