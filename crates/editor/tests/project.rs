//! The engine's own editor opens the project `--project` names; one it can't
//! open is said and nothing opens.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use nos_engine::{level::Level, project::PROJECT_FILE};

/// A folder of this test's own, empty (every package's tests share the one above it).
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("editor").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs the editor by itself (hidden): whether it ended well, what it said.
fn run(args: &[&str], from: &Path) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_editor")).current_dir(from).arg("--unattended").args(args).output().unwrap();
    let said = [output.stdout, output.stderr].map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).concat();
    (output.status.success(), said)
}

#[test]
fn a_project_that_cant_be_opened_is_said() {
    let dir = folder("cant-open");
    let cases: [(&[&str], &str); 3] = [
        (&["--project", "nowhere"], "There's no project folder"),
        (&["--project", "."], "isn't a project: it has no project.ron"),
        (&["--project", "--play"], "--project needs the project's folder after it"),
    ];
    for (args, why) in cases {
        let (ended_well, said) = run(args, &dir);
        assert!(!ended_well && said.starts_with("Nostic Engine Editor: ") && said.contains(why), "{args:?}: {said}");
    }
}

/// Needs a graphics card, as the editor does.
#[cfg(windows)]
#[test]
fn a_project_opens_with_its_levels_and_the_editor_keeps_its_files_there() {
    let dir = folder("small-game");
    std::fs::create_dir_all(dir.join("hall/assets/levels")).unwrap();
    std::fs::write(dir.join("hall").join(PROJECT_FILE), "()").unwrap();
    Level::empty("Hall").save(&dir.join("hall/assets/levels/Hall.level.ron")).unwrap();
    // Named by its file, as Unreal's .uproject is.
    let (ended_well, said) = run(&["--project", "hall/project.ron", "--ui-screenshot", "editor.png", "--frames", "10"], &dir);
    assert!(ended_well && dir.join("editor.png").exists(), "{said}");
    let last = std::fs::read_to_string(dir.join("hall/.editor/last_level")).unwrap_or_else(|e| panic!("{e}: {said}"));
    assert!(last.ends_with("Hall.level.ron"), "the project's first level: {last}");
    let _ = std::fs::remove_dir_all(&dir);
}
