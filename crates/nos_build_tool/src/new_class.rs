//! Making a new C++ class in a game (the editor's Tools > New C++ Class, as
//! Unreal's New C++ Class wizard and its `GameProjectUtils::AddCodeToProject`):
//! its `.h` and `.cpp`, made from the engine class it builds on, in the game's
//! classes folder, and listed in the game's classes file (the `.cpp` with
//! `NOS_GAME_CLASSES`), so the next build has it and Hot Reload brings it in.
//! Where the classes are is read from the game's `CMakeLists.txt`
//! (`nos_add_game(Name folder)`).
//!
//! ```ignore
//! let sources = GameSources::find(project)?;
//! sources.check_new_class("Lamp", &[])?;
//! let made = sources.add_class("Lamp", ParentClass::Actor)?;
//! ```

use std::path::{Path, PathBuf};

/// The engine class a new class builds on: the C++ classes of `nos/actor.hpp`.
/// Unreal: the New C++ Class wizard's common classes (`AActor`, `APawn`,
/// `ACharacter`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ParentClass {
    #[default]
    Actor,
    Pawn,
    Character,
}

impl ParentClass {
    pub const ALL: [Self; 3] = [Self::Actor, Self::Pawn, Self::Character];

    /// Its name, as the editor shows it ("Actor").
    pub fn name(self) -> &'static str {
        match self {
            Self::Actor => "Actor",
            Self::Pawn => "Pawn",
            Self::Character => "Character",
        }
    }

    /// Its name in C++ ("nos::Actor").
    pub fn cpp_name(self) -> &'static str {
        match self {
            Self::Actor => "nos::Actor",
            Self::Pawn => "nos::Pawn",
            Self::Character => "nos::Character",
        }
    }

    /// What a class built on it is, in a line.
    pub fn about(self) -> &'static str {
        match self {
            Self::Actor => "Placed in the level, with events: begin, tick, overlap, hit, end",
            Self::Pawn => "Builds on nos::Actor; can be told where to go and look",
            Self::Character => "Builds on nos::Pawn; walks, collides, climbs steps and finds its way",
        }
    }
}

/// Where a game's C++ classes are: the folder its `CMakeLists.txt` gives
/// `nos_add_game`, and the library's name.
#[derive(Clone, Debug, PartialEq)]
pub struct GameSources {
    /// The game's folder, with its CMakeLists.txt.
    pub project: PathBuf,
    /// The library's name ("Apartment").
    pub name: String,
    /// The classes' folder ("<project>/src").
    pub folder: PathBuf,
}

/// The files of one class, found in the classes' folder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClassFiles {
    pub header: Option<PathBuf>,
    pub source: Option<PathBuf>,
    /// The class it builds on as its header writes it ("nos::Actor", "Door"
    /// for a game's own), if it was read.
    pub parent: Option<String>,
}

/// What [`GameSources::add_class`] made.
#[derive(Clone, Debug, PartialEq)]
pub struct NewClass {
    pub header: PathBuf,
    pub source: PathBuf,
    /// The classes file it was listed in (made, if the game had none).
    pub classes_file: PathBuf,
    /// Why it couldn't be listed there, if it couldn't (its files were made:
    /// `NOS_CLASS(Name)` is to be added by hand).
    pub not_listed: Option<String>,
}

/// The words of C++ itself, which can't name a class.
const CPP_KEYWORDS: &[&str] = &[
    "alignas", "alignof", "and", "and_eq", "asm", "auto", "bitand", "bitor", "bool", "break", "case", "catch", "char",
    "char8_t", "char16_t", "char32_t", "class", "compl", "concept", "const", "consteval", "constexpr", "constinit",
    "const_cast", "continue", "co_await", "co_return", "co_yield", "decltype", "default", "delete", "do", "double",
    "dynamic_cast", "else", "enum", "explicit", "export", "extern", "false", "float", "for", "friend", "goto", "if",
    "inline", "int", "long", "mutable", "namespace", "new", "noexcept", "not", "not_eq", "nullptr", "operator", "or",
    "or_eq", "private", "protected", "public", "register", "reinterpret_cast", "requires", "return", "short",
    "signed", "sizeof", "static", "static_assert", "static_cast", "struct", "switch", "template", "this",
    "thread_local", "throw", "true", "try", "typedef", "typeid", "typename", "union", "unsigned", "using", "virtual",
    "void", "volatile", "wchar_t", "while", "xor", "xor_eq", "final", "override", "main", "std",
];

/// The macro that lists a game's classes.
const CLASSES_MACRO: &str = "NOS_GAME_CLASSES(";

/// Whether `name` can name a new C++ class: letters, digits and `_`, starting
/// with a letter, not a word of C++, not one of the engine's classes, nor
/// starting with `nos_` (the engine's). Why not, in words.
pub fn check_class_name(name: &str) -> Result<(), String> {
    let Some(first) = name.chars().next() else {
        return Err("Give the class a name".to_string());
    };
    if !first.is_ascii_alphabetic() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("A class's name has only letters, digits and _, and starts with a letter".to_string());
    }
    if CPP_KEYWORDS.contains(&name) {
        return Err(format!("{name} is a word of C++ itself"));
    }
    if ParentClass::ALL.iter().any(|p| p.name().eq_ignore_ascii_case(name)) {
        return Err(format!("{name} is one of the engine's classes: choose another name"));
    }
    let lower = name.to_ascii_lowercase();
    if lower == "nos" || lower.starts_with("nos_") {
        return Err("Names starting with nos_ are the engine's".to_string());
    }
    // The C API's own names: NosVec3, NosHit, NosClass...
    if name.strip_prefix("Nos").and_then(|rest| rest.chars().next()).is_some_and(|c| c.is_ascii_uppercase()) {
        return Err("Names starting with Nos and a capital are the engine's".to_string());
    }
    Ok(())
}

impl GameSources {
    /// The classes of the game in `project`, as its `CMakeLists.txt` names
    /// them (`nos_add_game(Name folder)`).
    pub fn find(project: &Path) -> Result<Self, String> {
        let lists = project.join("CMakeLists.txt");
        let text = std::fs::read_to_string(&lists).map_err(|e| format!("Couldn't read {}: {e}", lists.display()))?;
        let (name, folder) = nos_add_game_in(&text)
            .ok_or_else(|| format!("{} has no nos_add_game(Name folder) to say where the classes are", lists.display()))?;
        Ok(Self { project: project.to_path_buf(), name, folder: project.join(folder) })
    }

    /// `path` as it's said: from the game's folder, with `/` ("src/Door.h").
    pub fn shown(&self, path: &Path) -> String {
        path.strip_prefix(&self.project).unwrap_or(path).to_string_lossy().replace('\\', "/")
    }

    /// The `.cpp` in the classes' folder with `NOS_GAME_CLASSES` in it.
    pub fn classes_file(&self) -> Option<PathBuf> {
        let mut sources = files_in(&self.folder, &["cpp"]);
        sources.sort();
        // Read as UTF-8 or not (a file saved as Windows-1252 is still found).
        sources.into_iter().find(|file| std::fs::read(file).is_ok_and(|bytes| classes_list_in(&String::from_utf8_lossy(&bytes)).is_some()))
    }

    /// The classes file a game without one gets: `<library>.cpp`.
    fn first_classes_file(&self) -> PathBuf {
        self.folder.join(format!("{}.cpp", self.name))
    }

    /// The `.h` and `.cpp` of the class `class`: `<class>.h` and `.cpp` in the
    /// classes' folder, else the header and source that declare and define it.
    pub fn files_of(&self, class: &str) -> ClassFiles {
        let named = |ending: &str| Some(self.folder.join(format!("{class}.{ending}"))).filter(|f| f.is_file());
        let header = named("h").or_else(|| {
            let mut headers = files_in(&self.folder, &["h", "hpp", "hh", "hxx"]);
            headers.sort();
            headers.into_iter().find(|file| std::fs::read_to_string(file).is_ok_and(|text| parent_in(&text, class).is_some()))
        });
        let source = named("cpp").or_else(|| {
            let mut sources = files_in(&self.folder, &["cpp"]);
            sources.sort();
            let defined = format!("{class}::");
            sources.into_iter().find(|file| std::fs::read_to_string(file).is_ok_and(|text| text.contains(&defined)))
        });
        let parent = header.as_ref().and_then(|h| std::fs::read_to_string(h).ok()).and_then(|text| parent_in(&text, class));
        ClassFiles { header, source, parent }
    }

    /// The files a new class `name` gets.
    pub fn new_files(&self, name: &str) -> (PathBuf, PathBuf) {
        (self.folder.join(format!("{name}.h")), self.folder.join(format!("{name}.cpp")))
    }

    /// Whether a new class can be called `name` here: a good name
    /// ([`check_class_name`]), not one of `taken` (the classes there are, any
    /// case), its files not there yet and not listed already. Why not, in words.
    pub fn check_new_class(&self, name: &str, taken: &[String]) -> Result<(), String> {
        check_class_name(name)?;
        if let Some(other) = taken.iter().find(|t| t.eq_ignore_ascii_case(name)) {
            return Err(format!("There's a class called {other} already"));
        }
        let (header, source) = self.new_files(name);
        for file in [&header, &source] {
            if file.exists() {
                return Err(format!("{} is there already", self.shown(file)));
            }
        }
        match self.classes_file() {
            Some(file) => {
                let text = std::fs::read(&file).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default();
                if classes_list_in(&text).is_some_and(|list| list.iter().any(|c| c.eq_ignore_ascii_case(name))) {
                    return Err(format!("{name} is listed in {} already", self.shown(&file)));
                }
            }
            // Its .cpp would be the classes file still to be made.
            None if name.eq_ignore_ascii_case(&self.name) => {
                return Err(format!("{} will list the game's classes: choose another name", self.shown(&self.first_classes_file())));
            }
            None => {}
        }
        Ok(())
    }

    /// Makes the class `name` on `parent`: its `.h` and `.cpp` in the classes'
    /// folder (never over a file that's there), and lists it in the classes
    /// file, made as `<library>.cpp` if the game has none. `taken`: the
    /// classes there are. Nothing is written if it can't be made.
    pub fn add_class(&self, name: &str, parent: ParentClass, taken: &[String]) -> Result<NewClass, String> {
        self.check_new_class(name, taken)?;
        std::fs::create_dir_all(&self.folder).map_err(|e| format!("Couldn't make {}: {e}", self.folder.display()))?;
        let (header, source) = self.new_files(name);
        // The classes file's new text, and whether it's a new file.
        let (classes_file, listed) = match self.classes_file() {
            Some(file) => {
                let listed = match std::fs::read_to_string(&file) {
                    Ok(text) => list_class(&text, name),
                    Err(e) => Err(format!("couldn't read it as UTF-8 text ({e}): add NOS_CLASS({name}) to it by hand")),
                };
                (file, listed.map(|text| (text, false)))
            }
            None => {
                let file = self.first_classes_file();
                if file.exists() {
                    return Err(format!("{} has no NOS_GAME_CLASSES to list the class in", self.shown(&file)));
                }
                (file, Ok((new_classes_file(name), true)))
            }
        };
        write_new(&header, &class_header(name, parent))?;
        if let Err(why) = write_new(&source, &class_source(name, parent)) {
            let _ = std::fs::remove_file(&header);
            return Err(why);
        }
        let not_listed = match listed {
            Ok((text, true)) => write_new(&classes_file, &text).err(),
            Ok((text, false)) => write_over(&classes_file, &text).err(),
            Err(why) => Some(why),
        };
        Ok(NewClass { header, source, classes_file, not_listed })
    }
}

/// Writes `text` into `file`, which mustn't be there.
fn write_new(file: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    let mut out = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)
        .map_err(|e| format!("Couldn't make {}: {e}", file.display()))?;
    out.write_all(text.as_bytes()).map_err(|e| format!("Couldn't write {}: {e}", file.display()))
}

/// Puts `text` in place of `file`'s: written beside it, then moved over it,
/// so a failure halfway leaves the old file as it was.
fn write_over(file: &Path, text: &str) -> Result<(), String> {
    let mut temporary = file.as_os_str().to_owned();
    temporary.push(".new");
    let temporary = PathBuf::from(temporary);
    let _ = std::fs::remove_file(&temporary);
    write_new(&temporary, text)
        .and_then(|()| std::fs::rename(&temporary, file).map_err(|e| format!("Couldn't write {}: {e}", file.display())))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&temporary);
        })
}

/// The files in `folder` (not its subfolders) with one of `endings`.
fn files_in(folder: &Path, endings: &[&str]) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()).is_some_and(|e| endings.iter().any(|x| e.eq_ignore_ascii_case(x))))
        .collect()
}

/// `text` with its `//` and `/* */` comments made spaces, every byte of them
/// (lines kept), so places in it are places in `text`; strings are kept.
fn blank_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let blank = |out: &mut String, c: char| {
        if c == '\n' {
            out.push('\n');
        } else {
            out.extend(std::iter::repeat_n(' ', c.len_utf8()));
        }
    };
    while let Some(c) = chars.next() {
        match (c, chars.peek().copied()) {
            ('"', _) => {
                out.push(c);
                while let Some(c) = chars.next() {
                    out.push(c);
                    if c == '\\' {
                        out.extend(chars.next());
                    } else if c == '"' || c == '\n' {
                        break;
                    }
                }
            }
            ('/', Some('/')) => {
                blank(&mut out, c);
                while let Some(&c) = chars.peek() {
                    if c == '\n' {
                        break;
                    }
                    blank(&mut out, c);
                    chars.next();
                }
            }
            ('/', Some('*')) => {
                blank(&mut out, c);
                blank(&mut out, chars.next().unwrap_or(' '));
                let mut last = ' ';
                for c in chars.by_ref() {
                    blank(&mut out, c);
                    if last == '*' && c == '/' {
                        break;
                    }
                    last = c;
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// The name and folder in a CMakeLists.txt's `nos_add_game(Name folder)`.
fn nos_add_game_in(text: &str) -> Option<(String, String)> {
    let lines: String = text.lines().map(|line| line.split('#').next().unwrap_or("")).collect::<Vec<_>>().join("\n");
    let start = lines.find("nos_add_game(")? + "nos_add_game(".len();
    let inside = &lines[start..start + lines[start..].find(')')?];
    let mut words = inside.split_whitespace().map(|w| w.trim_matches('"'));
    let (name, folder) = (words.next()?, words.next()?);
    (!name.contains("${") && !folder.contains("${")).then(|| (name.to_string(), folder.to_string()))
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The class `class` builds on, as a header declares it (`class Lamp : public
/// nos::Actor`: "nos::Actor"; a game's own class: its name). None if it isn't
/// declared there with one.
pub fn parent_in(header: &str, class: &str) -> Option<String> {
    let text = blank_comments(header);
    for keyword in ["class", "struct"] {
        for (at, _) in text.match_indices(keyword) {
            let before = text[..at].chars().next_back();
            if before.is_some_and(is_name_char) {
                continue;
            }
            let rest = &text[at + keyword.len()..];
            if !rest.starts_with(char::is_whitespace) {
                continue;
            }
            let Some(rest) = rest.trim_start().strip_prefix(class) else { continue };
            if rest.starts_with(is_name_char) {
                continue;
            }
            let rest = rest.trim_start();
            let rest = rest.strip_prefix("final").filter(|r| !r.starts_with(is_name_char)).unwrap_or(rest).trim_start();
            let Some(bases) = rest.strip_prefix(':').filter(|r| !r.starts_with(':')) else { continue };
            let first = bases.split(['{', ',', ';']).next()?;
            let base = first.split_whitespace().find(|w| !matches!(*w, "public" | "protected" | "private" | "virtual"))?;
            return Some(base.to_string());
        }
    }
    None
}

/// Where `NOS_GAME_CLASSES(...)`'s list is in `text` (at a line's start, not
/// in a comment): the byte range inside its brackets.
fn classes_range(text: &str) -> Option<(usize, usize)> {
    let clean = blank_comments(text);
    let start = clean
        .match_indices(CLASSES_MACRO)
        .find(|(at, _)| clean[..*at].rsplit('\n').next().is_some_and(|before| before.trim().is_empty()))?
        .0
        + CLASSES_MACRO.len();
    let mut depth = 1;
    for (i, c) in clean[start..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some((start, start + i));
                }
            }
            _ => {}
        }
    }
    None
}

/// The classes `NOS_GAME_CLASSES(...)` lists in `text` (`NOS_CLASS(Door)`:
/// "Door"), if it's there.
pub fn classes_list_in(text: &str) -> Option<Vec<String>> {
    let (start, end) = classes_range(text)?;
    let inside = blank_comments(&text[start..end]);
    Some(
        inside
            .split("NOS_CLASS(")
            .skip(1)
            .filter_map(|rest| rest.split(')').next())
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .collect(),
    )
}

/// `text`, a classes file, with the class `name` listed: `#include "name.h"`
/// beside the other classes' headers and `NOS_CLASS(name)` in
/// `NOS_GAME_CLASSES`, each in order if they were in order, else at the end; its
/// kinds of data (`NOS_DATA(...)`) stay after the classes, as they were. Why not,
/// if the list has anything else in it.
pub fn list_class(text: &str, name: &str) -> Result<String, String> {
    // The lines it adds end as the file's first line does; the others stay as they are.
    let eol = match text.find('\n') {
        Some(at) if text[..at].ends_with('\r') => "\r\n",
        _ => "\n",
    };
    let (start, end) = classes_range(text).ok_or("there's no NOS_GAME_CLASSES(...) to list it in")?;
    let inside = &text[start..end];
    let (mut items, mut data) = (Vec::<String>::new(), Vec::<String>::new());
    for item in inside.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let is = |made_by: &str| {
            item.strip_prefix(made_by).and_then(|r| r.strip_suffix(')')).is_some_and(|n| !n.contains(['(', ')', '/']))
        };
        if is("NOS_CLASS(") {
            items.push(item.to_string());
        } else if is("NOS_DATA(") {
            data.push(item.to_string());
        } else {
            return Err(format!(
                "NOS_GAME_CLASSES has more in it than NOS_CLASS(...) and NOS_DATA(...): add NOS_CLASS({name}) to it by hand"
            ));
        }
    }
    let new_item = format!("NOS_CLASS({name})");
    insert_in_order(&mut items, new_item);
    items.append(&mut data);
    let indent = inside.lines().nth(1).map(|l| &l[..l.len() - l.trim_start().len()]).filter(|i| !i.is_empty()).unwrap_or("    ");
    let list = format!("{eol}{}{eol}", items.iter().map(|i| format!("{indent}{i}")).collect::<Vec<_>>().join(&format!(",{eol}")));
    let out = format!("{}{list}{}", &text[..start], &text[end..]);

    // The header, after the classes' own (not the engine's or nos_field_comments.h).
    let include = format!("#include \"{name}.h\"");
    let lines: Vec<&str> = out.split_inclusive('\n').collect();
    let is_class_include = |line: &str| {
        let line = line.trim();
        line.starts_with("#include \"") && !line.contains("nos_field_comments.h") && !line.contains("nos/")
    };
    let includes: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| is_class_include(l)).map(|(i, _)| i).collect();
    let at = match (includes.first(), includes.last()) {
        (Some(_), Some(&last)) => {
            let sorted = includes.windows(2).all(|w| lines[w[0]].trim() <= lines[w[1]].trim());
            if sorted {
                includes.iter().copied().find(|&i| lines[i].trim() > include.as_str()).unwrap_or(last + 1)
            } else {
                last + 1
            }
        }
        // None yet: above nos_field_comments.h, else above the list.
        _ => lines
            .iter()
            .position(|l| l.contains("nos_field_comments.h") && l.trim().starts_with("#include"))
            .or_else(|| lines.iter().position(|l| l.trim_start().starts_with(CLASSES_MACRO)))
            .unwrap_or(0),
    };
    let mut lines: Vec<String> = lines.into_iter().map(str::to_string).collect();
    let count = lines.len();
    if let Some(last) = lines.last_mut().filter(|last| at == count && !last.ends_with('\n')) {
        last.push_str(eol);
    }
    lines.insert(at, format!("{include}{eol}"));
    Ok(lines.concat())
}

/// Puts `item` among `items`: in order if they're in order, else at the end.
fn insert_in_order(items: &mut Vec<String>, item: String) {
    let sorted = items.windows(2).all(|w| w[0] <= w[1]);
    let at = if sorted { items.iter().position(|i| *i > item).unwrap_or(items.len()) } else { items.len() };
    items.insert(at, item);
}

/// A classes file for a game that had none, listing `name`.
fn new_classes_file(name: &str) -> String {
    format!(
        "// The game's classes. Each one listed here is in the editor: Assets > C++ Classes,\n\
         // and Properties > Actor class.\n\
         #include \"{name}.h\"\n\
         // The /// comments above their fields, read by the engine's header tool when\n\
         // building: the fields' tooltips in Properties.\n\
         #include \"nos_field_comments.h\"\n\
         \n\
         NOS_GAME_CLASSES(\n    NOS_CLASS({name})\n)\n"
    )
}

/// The `.h` of a new class `name` on `parent`.
pub fn class_header(name: &str, parent: ParentClass) -> String {
    let move_done = if parent == ParentClass::Character {
        "    /// A move from nav.move_to ended: arrived, blocked or stopped.\n    void on_move_done(nos::MoveEnd how) override;\n"
    } else {
        ""
    };
    format!(
        "#pragma once\n\
         #include <nos/actor.hpp>\n\
         \n\
         /// {name}: say here what it is and does.\n\
         class {name} : public {cpp} {{\n\
         public:\n\
         \x20   // The fields the editor shows under Properties: declare them here, a ///\n\
         \x20   // comment above each for its tooltip, and add each in fields():\n\
         \x20   //\n\
         \x20   //     /// How fast it turns, in degrees a second.\n\
         \x20   //     float speed = 90.0f;\n\
         \x20   //\n\
         \x20   //     static void fields(nos::Fields<{name}>& f) {{ f.add(\"speed\", &{name}::speed); }}\n\
         \n\
         \x20   /// Once, when play starts or it's spawned.\n\
         \x20   void on_begin() override;\n\
         \x20   /// Every frame, with the seconds since the last one.\n\
         \x20   void on_tick(float dt) override;\n\
         {move_done}\
         }};\n",
        cpp = parent.cpp_name(),
    )
}

/// The `.cpp` of a new class `name` on `parent`.
pub fn class_source(name: &str, parent: ParentClass) -> String {
    let move_done = if parent == ParentClass::Character {
        format!("\nvoid {name}::on_move_done([[maybe_unused]] nos::MoveEnd how) {{\n}}\n")
    } else {
        String::new()
    };
    format!(
        "#include \"{name}.h\"\n\
         \n\
         void {name}::on_begin() {{\n\
         }}\n\
         \n\
         void {name}::on_tick([[maybe_unused]] float dt) {{\n\
         }}\n\
         {move_done}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nos_new_class_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The Apartment's classes file, as it is.
    const APARTMENT: &str = "// The Apartment's classes.\n\
#include \"Camcorder.h\"\n\
#include \"Door.h\"\n\
#include \"Stalker.h\"\n\
// The /// comments above their fields.\n\
#include \"nos_field_comments.h\"\n\
\n\
NOS_GAME_CLASSES(\n    NOS_CLASS(Camcorder),\n    NOS_CLASS(Door),\n    NOS_CLASS(Stalker)\n)\n";

    #[test]
    fn a_name_is_a_cpp_name_and_not_the_engines() {
        assert_eq!(check_class_name("Lamp"), Ok(()));
        assert_eq!(check_class_name("Lamp_2"), Ok(()));
        assert_eq!(check_class_name(""), Err("Give the class a name".to_string()));
        for bad in ["2Lamp", "_Lamp", "Lamp Post", "Lampé", "Lamp-2"] {
            assert!(check_class_name(bad).unwrap_err().starts_with("A class's name has only letters"), "{bad}");
        }
        assert_eq!(check_class_name("class"), Err("class is a word of C++ itself".to_string()));
        assert!(check_class_name("character").unwrap_err().contains("one of the engine's classes"));
        assert!(check_class_name("nos_lamp").is_err());
        assert_eq!(check_class_name("Nostalgia"), Ok(()));
        // The C API's names (engine.h).
        for engine_name in ["NosVec3", "NosHit", "NosClass", "Nos"] {
            assert!(check_class_name(engine_name).is_err(), "{engine_name}");
        }
    }

    #[test]
    fn the_classes_folder_is_read_from_cmake_lists() {
        assert_eq!(nos_add_game_in("project(A CXX)\nnos_add_game(Apartment src)\n"), Some(("Apartment".into(), "src".into())));
        assert_eq!(nos_add_game_in("# nos_add_game(Old old)\nnos_add_game( \"My_Game\"  \"Source/Game\" )"), Some(("My_Game".into(), "Source/Game".into())));
        assert_eq!(nos_add_game_in("nos_add_game(${NAME} src)"), None, "a variable isn't followed");
        assert_eq!(nos_add_game_in("add_library(x)"), None);
    }

    #[test]
    fn a_class_is_listed_in_order_with_its_header() {
        let listed = list_class(APARTMENT, "Lamp").unwrap();
        assert_eq!(
            listed,
            "// The Apartment's classes.\n\
#include \"Camcorder.h\"\n\
#include \"Door.h\"\n\
#include \"Lamp.h\"\n\
#include \"Stalker.h\"\n\
// The /// comments above their fields.\n\
#include \"nos_field_comments.h\"\n\
\n\
NOS_GAME_CLASSES(\n    NOS_CLASS(Camcorder),\n    NOS_CLASS(Door),\n    NOS_CLASS(Lamp),\n    NOS_CLASS(Stalker)\n)\n"
        );
        assert_eq!(classes_list_in(&listed).unwrap(), ["Camcorder", "Door", "Lamp", "Stalker"]);
        // Last, and at the end when the list isn't in order.
        let last = list_class(APARTMENT, "Zombie").unwrap();
        assert!(last.contains("#include \"Stalker.h\"\n#include \"Zombie.h\"\n// The ///"), "{last}");
        assert_eq!(classes_list_in(&last).unwrap().last().map(String::as_str), Some("Zombie"));
        let unordered = APARTMENT.replace("NOS_CLASS(Camcorder),\n    NOS_CLASS(Door)", "NOS_CLASS(Door),\n    NOS_CLASS(Camcorder)");
        assert_eq!(classes_list_in(&list_class(&unordered, "Bell").unwrap()).unwrap(), ["Door", "Camcorder", "Stalker", "Bell"]);
        // An empty list, on one line.
        let empty = "#include \"nos_field_comments.h\"\nNOS_GAME_CLASSES()\n";
        assert_eq!(list_class(empty, "Lamp").unwrap(), "#include \"Lamp.h\"\n#include \"nos_field_comments.h\"\nNOS_GAME_CLASSES(\n    NOS_CLASS(Lamp)\n)\n");
        // Only what the engine writes is changed.
        let odd = "NOS_GAME_CLASSES(\n    NOS_CLASS(Door), // the front door\n    MY_CLASSES\n)\n";
        assert!(list_class(odd, "Lamp").unwrap_err().contains("add NOS_CLASS(Lamp) to it by hand"));
        assert!(list_class("// NOS_GAME_CLASSES(NOS_CLASS(A))\n", "Lamp").is_err(), "not in a comment");
        // Kinds of data stay as they were, after the classes.
        let data = "NOS_GAME_CLASSES(\n    NOS_CLASS(Door),\n    NOS_DATA(Item),\n    NOS_DATA(Lock)\n)\n";
        let listed = list_class(data, "Lamp").unwrap();
        assert!(listed.ends_with("    NOS_CLASS(Door),\n    NOS_CLASS(Lamp),\n    NOS_DATA(Item),\n    NOS_DATA(Lock)\n)\n"), "{listed}");
        assert_eq!(classes_list_in(&listed).unwrap(), ["Door", "Lamp"], "not classes");
        // Windows' line ends: what's added ends as the file does.
        let windows = list_class(&APARTMENT.replace('\n', "\r\n"), "Lamp").unwrap();
        assert_eq!(windows, list_class(APARTMENT, "Lamp").unwrap().replace('\n', "\r\n"));
        // Mixed: the lines that were there keep theirs.
        let mixed = "#include \"Door.h\"\r\n// a note\n#include \"nos_field_comments.h\"\r\nNOS_GAME_CLASSES(\r\n    NOS_CLASS(Door)\r\n)\r\n";
        assert_eq!(
            list_class(mixed, "Lamp").unwrap(),
            "#include \"Door.h\"\r\n#include \"Lamp.h\"\r\n// a note\n#include \"nos_field_comments.h\"\r\nNOS_GAME_CLASSES(\r\n    NOS_CLASS(Door),\r\n    NOS_CLASS(Lamp)\r\n)\r\n"
        );
    }

    #[test]
    fn the_parent_class_is_read_from_the_header() {
        let header = class_header("Lamp", ParentClass::Pawn);
        assert_eq!(parent_in(&header, "Lamp").as_deref(), Some("nos::Pawn"));
        assert_eq!(parent_in("class Door final : public Hinged, public Other {", "Door").as_deref(), Some("Hinged"));
        assert_eq!(parent_in("struct Bell:nos::Actor{};", "Bell").as_deref(), Some("nos::Actor"));
        assert_eq!(parent_in("// class Lamp : public nos::Actor\nclass Other : public nos::Actor {};", "Lamp"), None);
        assert_eq!(parent_in("class Lamp;", "Lamp"), None);
    }

    #[test]
    fn a_new_class_is_made_beside_the_others_and_listed() {
        let dir = folder("add");
        std::fs::write(dir.join("CMakeLists.txt"), "nos_add_game(Game src)\n").unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/Game.cpp"), APARTMENT).unwrap();
        std::fs::write(dir.join("src/Door.h"), "#pragma once\nclass Door : public nos::Actor {};\n").unwrap();
        let sources = GameSources::find(&dir).unwrap();
        assert_eq!((sources.name.as_str(), sources.folder.clone()), ("Game", dir.join("src")));
        assert_eq!(sources.classes_file(), Some(dir.join("src/Game.cpp")));

        let made = sources.add_class("Lamp", ParentClass::Character, &[]).unwrap();
        assert_eq!((made.header.clone(), made.source.clone()), (dir.join("src/Lamp.h"), dir.join("src/Lamp.cpp")));
        assert_eq!(made.not_listed, None);
        let header = std::fs::read_to_string(&made.header).unwrap();
        assert!(header.contains("class Lamp : public nos::Character {") && header.contains("void on_move_done(nos::MoveEnd how) override;"), "{header}");
        let source = std::fs::read_to_string(&made.source).unwrap();
        assert!(source.starts_with("#include \"Lamp.h\"") && source.contains("void Lamp::on_move_done("), "{source}");
        let classes = std::fs::read_to_string(dir.join("src/Game.cpp")).unwrap();
        assert!(classes_list_in(&classes).unwrap().contains(&"Lamp".to_string()));
        assert_eq!(sources.files_of("Lamp"), ClassFiles { header: Some(made.header.clone()), source: Some(made.source), parent: Some("nos::Character".into()) });
        assert_eq!(sources.files_of("Door").parent.as_deref(), Some("nos::Actor"));

        // Never twice, nor over a file or a class that's there.
        assert_eq!(sources.check_new_class("Lamp", &[]), Err("src/Lamp.h is there already".to_string()));
        // Any case: Windows' files are the same.
        assert!(sources.check_new_class("door", &[]).is_err());
        assert_eq!(sources.check_new_class("stalker", &[]), Err("stalker is listed in src/Game.cpp already".to_string()));
        assert_eq!(sources.check_new_class("Bell", &["BELL".into()]), Err("There's a class called BELL already".to_string()));
        assert!(sources.add_class("Lamp", ParentClass::Actor, &[]).is_err());
        assert_eq!(std::fs::read_to_string(dir.join("src/Lamp.h")).unwrap(), header, "left as it was");
        assert!(!dir.join("src/Game.cpp.new").exists(), "written beside it, then moved over it");
        let _ = std::fs::remove_dir_all(&dir);

        // A classes file that isn't UTF-8 (Windows-1252) is still the one: no second is made.
        let old = folder("ansi");
        std::fs::write(old.join("CMakeLists.txt"), "nos_add_game(Game src)\n").unwrap();
        std::fs::create_dir_all(old.join("src")).unwrap();
        let mut ansi = b"// Caf\xe9's classes\n".to_vec();
        ansi.extend_from_slice(b"NOS_GAME_CLASSES(\n    NOS_CLASS(Door)\n)\n");
        std::fs::write(old.join("src/Classes.cpp"), &ansi).unwrap();
        let sources = GameSources::find(&old).unwrap();
        assert_eq!(sources.classes_file(), Some(old.join("src/Classes.cpp")));
        assert!(sources.check_new_class("door", &[]).unwrap_err().ends_with("listed in src/Classes.cpp already"));
        let made = sources.add_class("Lamp", ParentClass::Actor, &[]).unwrap();
        assert!(made.not_listed.unwrap().contains("add NOS_CLASS(Lamp) to it by hand"));
        assert!(made.header.is_file() && !old.join("src/Game.cpp").exists());
        assert_eq!(std::fs::read(old.join("src/Classes.cpp")).unwrap(), ansi, "left as it was");
        let _ = std::fs::remove_dir_all(&old);
    }

    #[test]
    fn a_game_without_classes_gets_a_classes_file() {
        let dir = folder("first");
        std::fs::write(dir.join("CMakeLists.txt"), "nos_add_game(Cellar code)\n").unwrap();
        let sources = GameSources::find(&dir).unwrap();
        assert_eq!(sources.classes_file(), None);
        // A first class named as the game would be written over by its classes file.
        assert_eq!(sources.check_new_class("cellar", &[]), Err("code/Cellar.cpp will list the game's classes: choose another name".to_string()));
        assert!(sources.add_class("Cellar", ParentClass::Actor, &[]).is_err());
        assert!(!dir.join("code/Cellar.h").exists() && !dir.join("code/Cellar.cpp").exists());
        let made = sources.add_class("Rat", ParentClass::Actor, &[]).unwrap();
        assert_eq!(made.classes_file, dir.join("code/Cellar.cpp"));
        let classes = std::fs::read_to_string(&made.classes_file).unwrap();
        assert_eq!(classes_list_in(&classes).unwrap(), ["Rat"]);
        assert!(classes.contains("#include \"Rat.h\"\n") && classes.contains("#include \"nos_field_comments.h\""));
        assert_eq!(sources.classes_file(), Some(made.classes_file));
        // Once listed there, a class can take the game's name: its .cpp isn't the list.
        assert!(sources.check_new_class("Cellar", &[]).unwrap_err().ends_with("Cellar.cpp is there already"));
        let _ = std::fs::remove_dir_all(&dir);

        let none = folder("none");
        assert!(GameSources::find(&none).unwrap_err().starts_with("Couldn't read"));
        std::fs::write(none.join("CMakeLists.txt"), "project(X)\n").unwrap();
        assert!(GameSources::find(&none).unwrap_err().ends_with("has no nos_add_game(Name folder) to say where the classes are"));
        let _ = std::fs::remove_dir_all(&none);
    }
}
