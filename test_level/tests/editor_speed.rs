//! The editor without freezes (roadmap item 32): the Apartment's editor run
//! hidden, as the screenshot runs are, pressing G (Hide Editor Shapes),
//! dragging the Ceiling Tube Light's Tube length in Properties as a hand would,
//! and a static shape's Size (its light baked again), each frame timed
//! (`--frame-times`). No frame of theirs may be a freeze. On a copy of the
//! game's folder, so nothing is written into it. Needs a graphics card, as the
//! editor does.
#![cfg(windows)]

use std::path::{Path, PathBuf};

use nos_engine::prelude::*;

/// What a freeze is: a frame this slow (ms). Frames here take about 15 to 45.
const FREEZE_MS: f32 = 250.0;

/// The Properties row dragged by its name, which drags its number.
const TUBE_LENGTH: &str = "Tube length";

/// The game's folder, copied (its assets, settings and built classes,
/// as a finished game has them).
fn copy_of_the_game(name: &str) -> PathBuf {
    let game = apartment_tests::open_the_apartment();
    let copy = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&copy);
    for part in ["assets", "Binaries"] {
        copy_folder(&game.join(part), &copy.join(part));
    }
    std::fs::copy(game.join("project.ron"), copy.join("project.ron")).unwrap();
    copy
}

fn copy_folder(from: &Path, to: &Path) {
    let Ok(entries) = std::fs::read_dir(from) else { return };
    std::fs::create_dir_all(to).unwrap();
    for entry in entries.flatten() {
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        if from.is_dir() {
            copy_folder(&from, &to);
        } else {
            std::fs::copy(&from, &to).unwrap();
        }
    }
}

/// Each frame's number and time (ms), from `--frame-times`' file.
fn frame_times(file: &Path) -> Vec<(u32, f32)> {
    let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("no frame times in {}: {e}", file.display()));
    let lines = text.lines().skip(1);
    lines.filter_map(|line| {
        let mut columns = line.split(',');
        Some((columns.next()?.parse().ok()?, columns.next()?.parse().ok()?))
    }).collect()
}

/// Opens the Apartment in the editor, hidden, lit with `lighting`, `object`
/// selected and `what` done to it (presses and drags at frames); the level
/// saved after, each frame's time, and what the editor said.
fn time_the_editor(name: &str, lighting: &str, object: &str, what: &[&str]) -> (Level, Vec<(u32, f32)>, String) {
    let game = copy_of_the_game(&format!("editor-speed-{name}-{lighting}"));
    let level = game.join("assets/levels/Apartment.level.ron");
    std::fs::create_dir_all(game.join(".editor")).unwrap();
    std::fs::write(game.join(".editor/last_level"), level.to_string_lossy().as_bytes()).unwrap();
    let (times, saved, picture) = (game.join("frames.csv"), game.join("after.level.ron"), game.join("after.png"));
    // What it says goes to a file, shown only when it fails.
    let log = game.join("editor.log");
    let output = std::fs::File::create(&log).unwrap();
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_apartment-test-editor"))
        .args([Path::new("--project"), &game])
        .stdout(output.try_clone().unwrap())
        .stderr(output)
        .args(["--ui-screenshot", &picture.to_string_lossy(), "--frames", "340"])
        .args(["--lighting", lighting, "--camera", "0,1.6,1,0,-10", "--select", object])
        .args(what)
        .args(["--save-level", &format!("{}@330", saved.display())])
        .args(["--frame-times", &times.to_string_lossy()])
        .status()
        .unwrap();
    let said = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(status.success(), "the editor ended with {status}:\n{said}");
    assert!(said.contains("Loaded the game's C++ from"), "the project's library, found in its Binaries/:\n{said}");
    assert!(saved.exists(), "the level wasn't saved:\n{said}");
    (Level::load(&saved).unwrap(), frame_times(&times), said)
}

/// No frame in `timed` (by number) was a freeze.
fn no_freeze_in(frames: &[(u32, f32)], timed: impl std::ops::RangeBounds<u32>, at_least: usize) {
    let timed: Vec<&(u32, f32)> = frames.iter().filter(|(frame, _)| timed.contains(frame)).collect();
    assert!(timed.len() >= at_least, "{} frames timed", timed.len());
    let worst = timed.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    assert!(worst.1 < FREEZE_MS, "frame {} took {} ms", worst.0, worst.1);
}

fn no_freezes(lighting: &str) {
    let what = ["--press", "G@150,G@200", "--drag", &format!("{TUBE_LENGTH},200,0@250")];
    let (level, frames, _) = time_the_editor("g-tube", lighting, "Ceiling Tube Light", &what);
    let tube = level.objects.iter().find(|o| o.name == "Ceiling Tube Light").unwrap();
    let ObjectKind::PointLight { length, .. } = tube.kind else { panic!("{:?}", tube.kind) };
    assert!(length > 3.0, "{TUBE_LENGTH} was dragged by its name from 1.2 m: {length} (is the row still called so?)");
    // From before G to after the drag: past loading and the first bake.
    no_freeze_in(&frames, 140..=320, 171);
}

#[test]
fn hiding_editor_shapes_and_dragging_a_tube_length_never_freeze() {
    // One after the other: together they'd share the graphics card.
    no_freezes("per-vertex");
    no_freezes("per-pixel");
}

#[test]
fn a_static_shape_s_size_dragged_bakes_its_light_without_a_freeze() {
    // The Breakfast Bar is static: its light is baked again after its Size
    // changes, as all of it was when the level opened, both in the background.
    let (level, frames, said) = time_the_editor("size", "per-vertex", "Breakfast Bar", &["--drag", "Size/X,60,0@250"]);
    let bar = level.objects.iter().find(|o| o.name == "Breakfast Bar").unwrap();
    let ObjectKind::Primitive { shape: Shape::Cuboid { size }, .. } = &bar.kind else { panic!("{:?}", bar.kind) };
    assert!(size[0] > 2.9, "Size X was dragged from 2.8 m: {size:?} (is the row still called so?)");
    // The level lit after the edit, before the picture (which waits for the
    // light): a bake ended after the drag.
    let dragged = said.find("Simulated drag").unwrap_or_else(|| panic!("no drag:\n{said}"));
    let lit_after = said[dragged..].contains("Baked vertex lighting");
    let pictured = said[dragged..].find("Auto screenshot").zip(said[dragged..].find("Baked vertex lighting"));
    assert!(lit_after && pictured.is_some_and(|(picture, baked)| baked < picture), "lit after the edit, then the picture:\n{said}");
    // From the level's first bake on to the picture (the first frames open
    // the window, Bevy's surface and pipelines: about half a second).
    no_freeze_in(&frames, 8.., 320);
}
