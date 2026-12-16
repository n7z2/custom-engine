//! The engine's code names were `ps2` (`ps2_engine`, `ps2::Actor`, `Ps2Api`,
//! `PS2_CLASS`...) until they became `nos`. This test keeps the old name from
//! coming back: no file or folder in the repo is named with it, and no code,
//! comment or doc says it, any case. What may still say it: "PS2" as the
//! console's name in prose about the look ("the PS2 look", "PS2-era"), the
//! session log (it's history), and the few places listed in `ALLOWED` that
//! keep old files and shaders working. Folders Git and Cargo keep (`.git`,
//! `target`) and Claude Code's own (`.claude`) aren't looked in.

use std::path::{Path, PathBuf};

/// Files that may say the old name anywhere: history, and this test.
const EXEMPT: &[&str] = &["docs/SESSION_LOG.md", "crates/nos_engine/tests/old_name.rs"];

/// A line of this file may say the old name when it has this in it.
const ALLOWED: &[(&str, &str)] = &[
    // A game's shader importing the module by its old name still compiles.
    ("crates/nos_engine/src/render/screen_effect.rs", "ps2::screen_effect"),
    // The roadmap item that did the rename names what it renamed.
    ("docs/ROADMAP.md", "Rename ps2 to nos"),
];

/// Files whose text is read; others (pictures, models, sounds) only by name.
const TEXT: &[&str] = &["rs", "toml", "lock", "h", "hpp", "c", "cpp", "wgsl", "ron", "md", "cmd", "sh", "py", "txt", "json", "gitignore", "gitattributes"];

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let shown = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            if matches!(name.as_str(), ".git" | "target" | ".claude") {
                continue;
            }
            out.extend(old_name_in(&name).then(|| format!("{shown}/: the folder's name")));
            walk(&path, root, out);
            continue;
        }
        out.extend(old_name_in(&name).then(|| format!("{shown}: the file's name")));
        let extension = path.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or(name.trim_start_matches('.').to_owned());
        if !TEXT.contains(&extension.as_str()) || EXEMPT.contains(&shown.as_str()) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        for (number, line) in text.lines().enumerate() {
            let allowed = ALLOWED.iter().any(|(file, needle)| *file == shown && line.contains(needle));
            if !allowed && old_name_in(line) {
                out.push(format!("{shown}:{}: {}", number + 1, line.trim()));
            }
        }
    }
}

/// Whether `text` says the old name, any case, other than "PS2" on its own
/// (the console, in prose).
fn old_name_in(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let bytes = text.as_bytes();
    let part = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b':';
    lower.match_indices("ps2").any(|(at, _)| {
        let word = &text[at..at + 3] == "PS2";
        let before = at.checked_sub(1).map(|i| bytes[i]);
        let after = bytes.get(at + 3).copied();
        !(word && !before.is_some_and(part) && !after.is_some_and(part))
    })
}

#[test]
fn nothing_is_named_with_the_old_name() {
    let root = workspace();
    let mut found = Vec::new();
    walk(&root, &root, &mut found);
    assert!(found.is_empty(), "the engine's old name, now nos:\n{}", found.join("\n"));
}

#[test]
fn the_check_finds_the_old_name_in_code_but_not_the_console() {
    for code in ["ps2_engine", "ps2::Actor", "Ps2Api", "PS2_CLASS", "include/ps2/", "nos::PS2", "the ps2 look"] {
        assert!(old_name_in(code), "{code}");
    }
    for prose in ["the PS2 look", "PS2-era", "a PS2's 448 lines", "(PS2)", "PS2"] {
        assert!(!old_name_in(prose), "{prose}");
    }
}
