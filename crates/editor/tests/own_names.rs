//! Rule 15: the editor shows its own panel, menu and feature names, never
//! Unreal's. Every text the editor's code writes (its string literals outside
//! the tests) is checked for Unreal's names from the rule's table and the
//! Unreal feature names it had before (Post Process Volume, Favorites...), and
//! for Unreal's own wording of menu lines and windows (Save Current Level,
//! Force Delete, Index [ 0 ]...). Every text counts, in any case, but the ones
//! used as ids (`egui::Id::new`, `.with`, `id_salt`) and a section's search
//! words. Comments may name Unreal (they say what a part is modelled on); a
//! line that has to read an old name (an older file's) is marked `// old name`.

use std::path::Path;

/// Unreal's names and wording, and what ours are.
const UNREAL: [(&str, &str); 61] = [
    ("Outliner", "Scene"),
    ("Details", "Properties"),
    ("World Settings", "Level Settings"),
    ("Content Browser", "Assets"),
    ("Content Drawer", "Asset Tray"),
    ("Dock in Layout", "Dock as Tab"),
    ("Place Actors", "Create"),
    ("Quick Add", "Create"),
    ("Selection Mode", "Select"),
    ("Sequencer", "Timeline"),
    ("Output Log", "Console"),
    ("Message Log", "Messages"),
    ("Editor Preferences", "Preferences"),
    ("Viewport 1", "Viewport"),
    ("Default Editor Layout", "Default Layout"),
    ("Live Coding", "Hot Reload"),
    ("Post Process", "Screen Effects / Effect Volume"),
    ("Favorites", "Pinned"),
    ("Show Only Modified", "Only Changed Settings"),
    ("Eject", "Detach"),
    ("Selected Viewport", "In Viewport"),
    ("Copy Display Name", "Copy Name"),
    ("Infinite Extent", "Everywhere"),
    ("Level Editor", "Panels"),
    ("Actor", "Object (code keeps its Actor classes)"),
    // Unreal's wording of menu lines, windows, tooltips and toasts (rule 15).
    ("Save Current Level", "Save Level"),
    ("Build Lighting", "Bake Lighting"),
    ("Lighting build", "Lighting baked"),
    ("Building lighting", "Baking lighting"),
    ("Unselect All", "Deselect All"),
    ("Snap to Floor", "Drop to Floor"),
    ("Load and Save", "Level"),
    ("Asset Actions", "Use"),
    ("Show in Explorer", "Show in Folder"),
    ("Copy File Path", "Copy Path"),
    ("Reference Viewer", "Where It's Used..."),
    ("Size Map", "Sizes..."),
    ("Delete Assets", "Delete from Assets"),
    ("Pending Deleted Assets", "To Delete"),
    ("Asset Referencers", "Used By"),
    ("Force Delete", "Delete Anyway"),
    ("Replace References", "Replace and Delete"),
    ("Array elements", "N items"),
    ("Index [", "[0]"),
    ("Adds Element", "Add an item at the end"),
    ("Removes All Elements", "Remove all items"),
    ("Hex Linear", "Linear Hex"),
    ("Hex sRGB", "Hex"),
    ("Current Asset", "Chosen"),
    ("Game View", "Hide Editor Shapes"),
    ("Screen Percentage", "Render Scale"),
    ("Custom Override", "Custom"),
    ("Current Mode", "Set by"),
    ("Use Defaults", "Back to Defaults"),
    ("Speed Scalar", "Multiplier"),
    ("Preserve Scale Ratio", "Keep Proportions"),
    ("Box Extent", "Half Size"),
    ("Collision Presets", "Triggered By"),
    ("OverlapAll", "Anything"),
    ("OverlapOnlyPawn", "Only Characters"),
    ("Light Complexity", "Light Count"),
];

/// The string literals of `source` before its tests, each with the line it
/// starts on, leaving out comments, literals starting on a line marked
/// `// old name` and those used as ids or search words ([`is_id`]). Read as one
/// text, so a literal continued over lines (a `\` at a line's end) is one;
/// char literals (`'"'`) and raw strings are known.
fn texts(source: &str) -> Vec<(usize, String)> {
    let body = source.split("#[cfg(test)]\nmod tests").next().unwrap_or(source);
    let old_lines: Vec<bool> = body.lines().map(|l| l.trim_end().ends_with("// old name")).collect();
    let chars: Vec<char> = body.chars().collect();
    let mut found = Vec::new();
    let (mut i, mut line) = (0, 1);
    while i < chars.len() {
        match chars[i] {
            '\n' => line += 1,
            '/' if chars.get(i + 1) == Some(&'/') => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            // A char literal: '"', '\'', '\\' (a lifetime has no closing quote).
            '\'' if chars.get(i + 1) == Some(&'\\') => {
                i += 3;
                while i < chars.len() && chars[i] != '\'' {
                    i += 1;
                }
            }
            '\'' if chars.get(i + 2) == Some(&'\'') => i += 2,
            // A raw string: r"..." or r#"..."#.
            'r' if !chars.get(i.wrapping_sub(1)).is_some_and(|c| c.is_alphanumeric() || *c == '_')
                && matches!(chars.get(i + 1), Some('"' | '#')) =>
            {
                let hashes = chars[i + 1..].iter().take_while(|c| **c == '#').count();
                if chars.get(i + 1 + hashes) == Some(&'"') {
                    let (from, at) = (line, i + 2 + hashes);
                    let close: String = std::iter::once('"').chain(std::iter::repeat_n('#', hashes)).collect();
                    let rest: String = chars[at..].iter().collect();
                    let end = rest.find(&close).unwrap_or(rest.len());
                    let text = &rest[..end];
                    line += text.matches('\n').count();
                    if !old_lines[from - 1] && !is_id(&chars[..i]) {
                        found.push((from, text.to_owned()));
                    }
                    i = at + text.chars().count() + close.chars().count();
                    continue;
                }
            }
            '"' => {
                let (from, at) = (line, i);
                let mut text = String::new();
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    match chars[i] {
                        '\\' => {
                            i += 1;
                            match chars.get(i) {
                                // A line continued: the break and the next line's indent go.
                                Some('\n') => {
                                    line += 1;
                                    while chars.get(i + 1).is_some_and(|c| c.is_whitespace()) {
                                        i += 1;
                                        if chars[i] == '\n' {
                                            line += 1;
                                        }
                                    }
                                }
                                Some('n') => text.push('\n'),
                                Some(c) => text.push(*c),
                                None => {}
                            }
                        }
                        '\n' => {
                            line += 1;
                            text.push('\n');
                        }
                        c => text.push(c),
                    }
                    i += 1;
                }
                if !old_lines[from - 1] && !is_id(&chars[..at]) {
                    found.push((from, text));
                }
            }
            _ => {}
        }
        i += 1;
    }
    found
}

/// `word` in `text` as a word of its own, any case (so "DetailsView.ron",
/// `--details-menu` and `details_tab` aren't "Details", but "DETAILS" is).
fn has_word(text: &str, word: &str) -> bool {
    let (text, word) = (text.to_lowercase(), word.to_lowercase());
    let joined = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    text.match_indices(&word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(joined) && !after.is_some_and(joined)
    })
}

/// Whether a literal after `before` (the source up to its quote) is an id or
/// a section's search words, never shown: the first in `egui::Id::new(...)`,
/// `.with(...)` or `id_salt(...)` (a tuple's first too), `let words = ...`, or
/// a Properties section's second argument (the method `self.section("Model",
/// "mesh static ...")`; `theme::section(ui, "Title", ...)`'s title is shown).
fn is_id(before: &[char]) -> bool {
    let end: String = before.iter().rev().filter(|c| !c.is_whitespace()).take(80).collect::<Vec<_>>().into_iter().rev().collect();
    let call = ["Id::new(", ".with(", "id_salt("].iter().any(|f| end.ends_with(f) || end.ends_with(&format!("{f}(")));
    let words = end.ends_with("letwords=");
    let section = end.rfind(".section(").is_some_and(|at| {
        let args = &end[at + ".section(".len()..];
        args.ends_with(',') && args.matches(',').count() == 1 && !args.contains(['(', ')'])
    });
    call || words || section
}

#[test]
fn the_editor_shows_no_unreal_names() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut wrong = Vec::new();
    let mut files = 0;
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        files += 1;
        let source = std::fs::read_to_string(&path).unwrap();
        for (line, text) in texts(&source) {
            for (unreal, ours) in UNREAL {
                if has_word(&text, unreal) {
                    let file = path.file_name().unwrap().to_string_lossy();
                    wrong.push(format!("{file}:{line}: \"{text}\" says {unreal} (ours: {ours})"));
                }
            }
        }
    }
    assert!(files > 20, "the editor's sources in {}", src.display());
    assert!(wrong.is_empty(), "Unreal's names in the editor (rule 15):\n{}", wrong.join("\n"));
}

#[test]
fn the_check_finds_a_name_and_skips_comments_and_old_names() {
    let source = "let a = \"Open the Outliner\";\n// \"Details\" in a comment\nconst OLD: &str = \"Details\"; // old name\nlet b = \"DetailsView.ron\";\n#[cfg(test)]\nmod tests {\n    \"Sequencer\"\n}";
    let found = texts(source);
    assert_eq!(found, [(1, "Open the Outliner".to_owned()), (4, "DetailsView.ron".to_owned())]);
    assert!(has_word(&found[0].1, "Outliner"));
    assert!(!has_word(&found[1].1, "Details"));
    assert_eq!(texts("let c = \"say \\\"Quick Add\\\" here\";")[0].1, "say \"Quick Add\" here");
}

#[test]
fn the_check_reads_continued_raw_and_char_literals() {
    // A literal over two lines (a `\` at the end of the first): one text,
    // from the line it starts on; the line after it counted right.
    let source = "let q = '\"';\nlet a = \"No tracks. \\\n     Bake one in the Details panel.\";\nlet b = \"Sequencer\";\nlet r = r#\"a \"Quick Add\" b\"#;";
    let found = texts(source);
    assert_eq!(
        found,
        [
            (2, "No tracks. Bake one in the Details panel.".to_owned()),
            (4, "Sequencer".to_owned()),
            (5, "a \"Quick Add\" b".to_owned()),
        ]
    );
    // Any case, as a word; ids and flags aren't words of the UI.
    assert!(has_word("LEVEL EDITOR", "Level Editor") && has_word("CURRENT ACTOR", "Actor"));
    assert!(!has_word("--details-menu", "Details") && !has_word("details_tab", "Details") && !has_word("Actors2", "Actor"));
}

#[test]
fn the_check_reads_lowercase_texts_but_not_ids_or_search_words() {
    // Lowercase words glued into a sentence are read too.
    let source = "let a = format!(\"{} actor selected\", n);\n\
        let id = egui::Id::new(\"details array\");\n\
        let b = id.with((\"details row\", 1));\n\
        ui.push_id(1, |ui| egui::ComboBox::from_id_salt(\"details preset\"));\n\
        let words = \"post process materials\";\n\
        self.section(\"Model\", \"mesh actor\", |ui, _| {});\n\
        self.section(title, \"actor words\", |ui, _| {});\n\
        theme::section(ui, \"Actor\", |ui| {});\n\
        field(ui, \"Name\", \"the actor's name\", &mut v);";
    let found: Vec<String> = texts(source).into_iter().map(|(_, t)| t).collect();
    assert_eq!(found, ["{} actor selected", "Model", "Actor", "Name", "the actor's name"]);
    assert!(has_word(&found[0], "Actor") && has_word("Index [ 0 ]", "Index ["));
}
