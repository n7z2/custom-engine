//! The game exe opens a project: the one `--project` names, or the one it's
//! beside, as a finished game is; one it can't open is said and nothing opens.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use nos_engine::{level::Level, project::PROJECT_FILE};

/// A folder of this test's own, empty (every package's tests share the one above it).
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("nos_game").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A small game in `dir`: its settings and its start level.
fn small_game(dir: &Path) {
    std::fs::create_dir_all(dir.join("assets/levels")).unwrap();
    std::fs::write(dir.join(PROJECT_FILE), "(levels: (start_level: \"levels/Hall.level.ron\"))").unwrap();
    Level::empty("Hall").save(&dir.join("assets/levels/Hall.level.ron")).unwrap();
}

/// Runs `game` by itself (hidden), without cargo's own folder to fall back on:
/// whether it ended well, and what it said.
fn run(game: &Path, args: &[&str], from: &Path) -> (bool, String) {
    let mut command = Command::new(game);
    command.env_remove("CARGO_MANIFEST_DIR").env_remove("BEVY_ASSET_ROOT").current_dir(from);
    let output = command.arg("--unattended").args(args).output().unwrap();
    let said = [output.stdout, output.stderr].map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).concat();
    (output.status.success(), said)
}

#[test]
fn a_project_that_cant_be_opened_is_said() {
    let dir = folder("cant-open");
    let game = Path::new(env!("CARGO_BIN_EXE_nos_game"));
    let cases: [(&[&str], &str); 4] = [
        (&["--project", "nowhere"], "There's no project folder"),
        (&["--project", "."], "isn't a project: it has no project.ron"),
        (&["--project"], "--project needs the project's folder after it"),
        // Beside its exe there's none either.
        (&[], "--project <the game's folder> starts another"),
    ];
    for (args, why) in cases {
        let (ended_well, said) = run(game, args, &dir);
        assert!(!ended_well && said.contains("Couldn't start the game: ") && said.contains(why), "{args:?}: {said}");
    }
    std::fs::write(dir.join(PROJECT_FILE), "(levels: oops)").unwrap();
    let (ended_well, said) = run(game, &["--project", "."], &dir);
    assert!(!ended_well && said.contains("Couldn't read ") && said.contains("project.ron: 1:"), "the place in it: {said}");
}

/// Needs a graphics card, as the game does.
#[cfg(windows)]
#[test]
fn a_game_opens_with_project_or_beside_its_exe() {
    let dir = folder("small-game");
    small_game(&dir.join("hall"));
    let exe = Path::new(env!("CARGO_BIN_EXE_nos_game"));
    let opens = |exe: &Path, args: &[&str], picture: &str| {
        let args = [args, &["--screenshot", picture, "--frames", "5"]].concat();
        let (ended_well, said) = run(exe, &args, &dir);
        assert!(ended_well && said.contains("Hall.level.ron"), "its start level: {said}");
        assert!(dir.join(picture).exists(), "{picture}, where it was run from: {said}");
    };
    opens(exe, &["--project", "hall"], "project.png");
    // A finished game: the same exe, renamed, beside its project.
    let finished = dir.join("hall").join(format!("Hall{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(exe, &finished).unwrap();
    opens(&finished, &[], "finished.png");
    let _ = std::fs::remove_dir_all(&dir);
}
