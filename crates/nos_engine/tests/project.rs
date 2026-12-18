//! A program opens one project, and everything is read from it. In a program of
//! its own, as a project stays open until the program ends.

use std::path::PathBuf;

use nos_engine::project::{open_project, opened_project, project_dir, ProjectSettings, PROJECT_FILE};

#[test]
fn a_second_different_project_is_refused() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("two-projects");
    let (hall, cellar) = (dir.join("hall"), dir.join("cellar"));
    for project in [&hall, &cellar] {
        std::fs::create_dir_all(project).unwrap();
        std::fs::write(project.join(PROJECT_FILE), "()").unwrap();
    }
    assert!(open_project(&dir.join("nowhere")).is_err());
    assert_eq!(opened_project(), None, "one that can't be opened leaves none open");

    assert_eq!(open_project(&hall), Ok(hall.clone()));
    assert_eq!(open_project(&hall.join(PROJECT_FILE)), Ok(hall.clone()), "the same one again is fine");
    let refused = open_project(&cellar).unwrap_err();
    assert!(refused.contains("cellar") && refused.ends_with("hall is open already"), "{refused}");

    // Still the first, and all of it.
    assert_eq!(opened_project(), Some(hall.as_path()));
    assert_eq!((project_dir(), ProjectSettings::file()), (hall.clone(), hall.join(PROJECT_FILE)));
    assert_eq!(nos_engine::asset_root(), hall.join("assets"));
    assert_eq!(ProjectSettings::default().name(), "hall");
    let _ = std::fs::remove_dir_all(&dir);
}
