//! The header tool for C++ games: reads the `///` comments above the fields of a
//! game's class headers and writes them into a header the game compiles in,
//! `nos_field_comments.h`, so Details shows each comment as its field's tooltip,
//! as Unreal's header tool does for a `UPROPERTY`'s comment. A tooltip given in
//! code (`f.add(...).tooltip("...")`) still wins.
//!
//! A game built with CMake runs it as a program (`nos_header_tool <folder> <out
//! folder>`, [`run`]; the engine's `cmake/NosGame.cmake` does). A game's
//! `build.rs` can call it instead, before compiling its classes, with the paths of
//! its headers, and adds the folder it wrote to to the include path; the file
//! with `NOS_GAME_CLASSES` includes the header (guide: `docs/manual/Cpp.md`,
//! "Tooltips from comments"):
//!
//! ```ignore
//! let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
//! let headers = nos_header_tool::headers_in("src").unwrap();
//! nos_header_tool::write_field_comments(&headers, &out).unwrap();
//! build.include(&out); // the cc::Build of the classes
//! ```
//!
//! What it reads, in a class or struct (also nested, or in a namespace):
//! - `///` lines right above a field (several make one tooltip: lines are joined
//!   with spaces, an empty `///` line starts a new one), or a `/** ... */` block;
//! - `///<` after a field, on its line, for that field;
//! - fields declared together (`float a, b;`) share the comment;
//! - `f.add("name", &Class::member)` in the class, so a field named otherwise
//!   than its member still gets the member's comment.
//!
//! Comments above functions, types, `static` and `using` lines are left out.
//! It only reads, never compiles: what the preprocessor would change (macros,
//! `#if`) isn't seen.

use std::{
    fmt::Write as _,
    io,
    path::{Path, PathBuf},
};

/// The name of the header [`write_field_comments`] writes.
pub const HEADER_NAME: &str = "nos_field_comments.h";

/// The comment above one field of a class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldComment {
    /// The class, with the namespaces and classes it's in (`"Door"`,
    /// `"game::Door"`, `"Outer::Inner"`).
    pub class: String,
    /// The field, as declared (or as `f.add` names it).
    pub field: String,
    /// The comment, without its `///`.
    pub text: String,
}

/// The `.h` and `.hpp` files of a folder (not its subfolders), sorted by name.
pub fn headers_in(folder: impl AsRef<Path>) -> io::Result<Vec<PathBuf>> {
    let mut headers: Vec<PathBuf> = std::fs::read_dir(folder)?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| matches!(path.extension().and_then(|e| e.to_str()), Some("h" | "hpp" | "hh" | "hxx")))
        .collect();
    headers.sort();
    Ok(headers)
}

/// Reads the field comments of `headers` and writes them into
/// [`HEADER_NAME`] in `out_dir` (only if it changed); gives that file's path.
pub fn write_field_comments(headers: &[impl AsRef<Path>], out_dir: impl AsRef<Path>) -> io::Result<PathBuf> {
    let mut comments = Vec::new();
    for header in headers {
        let header = header.as_ref();
        let bytes = std::fs::read(header)
            .map_err(|e| io::Error::new(e.kind(), format!("can't read {}: {e}", header.display())))?;
        comments.extend(field_comments(&String::from_utf8_lossy(&bytes)));
    }
    let path = out_dir.as_ref().join(HEADER_NAME);
    let text = cpp_header(&comments);
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        std::fs::write(&path, text)?;
    }
    Ok(path)
}

/// What the header tool does as a program (`nos_header_tool <folder> <out
/// folder>`), as the engine's `cmake/NosGame.cmake` runs it before compiling a
/// game: reads the headers in the folder and writes [`HEADER_NAME`] into the out
/// folder, made if it isn't there; gives that file's path, or what's wrong.
pub fn run(args: &[String]) -> Result<PathBuf, String> {
    let [folder, out] = args else {
        return Err(format!("needs two folders, the headers' and where to write {HEADER_NAME}: nos_header_tool <folder> <out folder>"));
    };
    let headers = headers_in(folder).map_err(|e| format!("can't read the folder {folder}: {e}"))?;
    std::fs::create_dir_all(out).map_err(|e| format!("can't make the folder {out}: {e}"))?;
    write_field_comments(&headers, out).map_err(|e| e.to_string())
}

/// The C++ header giving `comments` to the engine's `actor.hpp`: a
/// `nos::game_field_comments(int)`, which `NOS_CLASS` takes where it's included.
pub fn cpp_header(comments: &[FieldComment]) -> String {
    let mut out = String::from(
        "// Made by nos_header_tool from the /// comments above the fields in the game's\n\
         // headers, each the tooltip of its field in Details. Don't edit: it's made again\n\
         // on every build. Included once, before NOS_GAME_CLASSES.\n\
         #pragma once\n\
         #include <nos/actor.hpp>\n\n\
         namespace nos {\n\n\
         [[maybe_unused]] static FieldComments game_field_comments(int) {\n",
    );
    if comments.is_empty() {
        out.push_str("    return {};\n");
    } else {
        out.push_str("    static const FieldComment list[] = {\n");
        for c in comments {
            let _ = writeln!(out, "        {{{}, {}, {}}},", cpp_string(&c.class), cpp_string(&c.field), cpp_string(&c.text));
        }
        out.push_str("    };\n    return {list, sizeof(list) / sizeof(list[0])};\n");
    }
    out.push_str("}\n\n}  // namespace nos\n");
    out
}

/// `text` as a C++ string literal. Anything but printable ASCII is written as
/// octal escapes of its UTF-8 bytes, so every compiler reads it the same
/// whatever its source character set (MSVC's isn't UTF-8 by default).
fn cpp_string(text: &str) -> String {
    let mut out = String::from("\"");
    for byte in text.bytes() {
        match byte {
            b'\\' => out.push_str("\\\\"),
            b'"' => out.push_str("\\\""),
            b'?' => out.push_str("\\?"),
            b'\n' => out.push_str("\\n"),
            b' '..=b'~' => out.push(byte as char),
            _ => {
                let _ = write!(out, "\\{byte:03o}");
            }
        }
    }
    out.push('"');
    out
}

// --- Reading ---

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Ident(String),
    /// A string literal's text, as written between its quotes.
    Str(String),
    /// `::`, or one other character.
    Punct(String),
    /// A `///` line or `/** */` block, cleaned.
    Doc(Vec<String>),
    /// `///<`, about what's before it.
    DocAfter(Vec<String>),
}

impl Token {
    fn is(&self, punct: &str) -> bool {
        matches!(self, Token::Punct(p) if p == punct)
    }
    fn is_word(&self, word: &str) -> bool {
        matches!(self, Token::Ident(w) if w == word)
    }
}

/// Splits a header into tokens, leaving out other comments, preprocessor lines
/// and character literals.
fn tokens(text: &str) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    // Only spaces since the last line break: a `#` starts a preprocessor line.
    let mut line_start = true;
    let at = |i: usize| chars.get(i).copied().unwrap_or('\0');
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            line_start = true;
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '#' && line_start {
            // To the end of the line, and the lines a `\` carries on to.
            while i < chars.len() && chars[i] != '\n' {
                // A `\` at the end of a line, `\n` or `\r\n`.
                if chars[i] == '\\' && at(i + 1) == '\n' {
                    i += 1;
                } else if chars[i] == '\\' && at(i + 1) == '\r' && at(i + 2) == '\n' {
                    i += 2;
                }
                i += 1;
            }
            continue;
        }
        line_start = false;
        if c == '/' && at(i + 1) == '/' {
            let start = i;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            let line: String = chars[start..i].iter().collect();
            if let Some(rest) = line.strip_prefix("///<") {
                out.push(Token::DocAfter(vec![clean_line(rest)]));
            } else if let Some(rest) = line.strip_prefix("///").filter(|rest| !rest.starts_with('/')) {
                // Lines in a row make one comment.
                match out.last_mut() {
                    Some(Token::Doc(lines)) => lines.push(clean_line(rest)),
                    _ => out.push(Token::Doc(vec![clean_line(rest)])),
                }
            }
            continue;
        }
        if c == '/' && at(i + 1) == '*' {
            let start = i;
            i += 2;
            while i < chars.len() && !(chars[i] == '*' && at(i + 1) == '/') {
                i += 1;
            }
            let body: String = chars[(start + 2).min(chars.len())..i.min(chars.len())].iter().collect();
            i += 2;
            // `/** ... */`, not `/**/` or `/*** ... */`.
            if let Some(body) = body.strip_prefix('*').filter(|b| !b.is_empty() && !b.starts_with('*')) {
                let (after, body) = match body.strip_prefix('<') {
                    Some(body) => (true, body),
                    None => (false, body),
                };
                let lines = body
                    .lines()
                    .map(|line| {
                        let line = line.trim_start();
                        clean_line(line.strip_prefix('*').unwrap_or(line))
                    })
                    .collect();
                out.push(if after { Token::DocAfter(lines) } else { Token::Doc(lines) });
            }
            continue;
        }
        if c == '"' {
            let (text, end) = string_at(&chars, i + 1);
            out.push(Token::Str(text));
            i = end;
            continue;
        }
        if c == '\'' {
            // A character literal: left out.
            i += 1;
            while i < chars.len() && chars[i] != '\'' && chars[i] != '\n' {
                if chars[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && at(i + 1).is_ascii_digit()) {
            // A number, digit separators (1'000) and exponents (1e-3) too.
            let start = i;
            i += 1;
            while i < chars.len() {
                let d = chars[i];
                let sign = (d == '+' || d == '-') && matches!(chars[i - 1], 'e' | 'E' | 'p' | 'P');
                if d.is_alphanumeric() || d == '.' || d == '_' || sign || (d == '\'' && at(i + 1).is_alphanumeric()) {
                    i += 1;
                } else {
                    break;
                }
            }
            out.push(Token::Ident(chars[start..i].iter().collect()));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            // A string's prefix (u8"x"), or a raw string (R"(x)").
            if at(i) == '"' && matches!(word.as_str(), "L" | "u" | "U" | "u8") {
                continue;
            }
            if at(i) == '"' && matches!(word.as_str(), "R" | "LR" | "uR" | "UR" | "u8R") {
                let (text, end) = raw_string_at(&chars, i + 1);
                out.push(Token::Str(text));
                i = end;
                continue;
            }
            out.push(Token::Ident(word));
            continue;
        }
        if c == ':' && at(i + 1) == ':' {
            out.push(Token::Punct("::".into()));
            i += 2;
            continue;
        }
        out.push(Token::Punct(c.to_string()));
        i += 1;
    }
    out
}

/// A comment's line without the space after its `///` and spaces at its end.
fn clean_line(rest: &str) -> String {
    rest.strip_prefix(' ').unwrap_or(rest).trim_end().to_owned()
}

/// The text of a string literal starting at `i` (after its `"`), as written, and
/// where it ends (after its `"`).
fn string_at(chars: &[char], mut i: usize) -> (String, usize) {
    let start = i;
    while i < chars.len() && chars[i] != '"' && chars[i] != '\n' {
        if chars[i] == '\\' {
            i += 1;
        }
        i += 1;
    }
    let end = i.min(chars.len());
    (chars[start..end].iter().collect(), (i + 1).min(chars.len()))
}

/// A raw string's text from `i` (after its `"`): `delim( ... )delim"`.
fn raw_string_at(chars: &[char], i: usize) -> (String, usize) {
    let Some(open) = chars[i..].iter().position(|&c| c == '(').map(|p| i + p) else {
        return (String::new(), chars.len());
    };
    let close: Vec<char> = std::iter::once(')').chain(chars[i..open].iter().copied()).chain(std::iter::once('"')).collect();
    let mut j = open + 1;
    while j + close.len() <= chars.len() {
        if chars[j..j + close.len()] == close[..] {
            return (chars[open + 1..j].iter().collect(), j + close.len());
        }
        j += 1;
    }
    (chars[open + 1..].iter().collect(), chars.len())
}

/// A comment's lines as one tooltip: lines joined with spaces, an empty line
/// starting a new one (a line break); "" for none.
fn comment_text(lines: &[String]) -> String {
    let mut paragraphs: Vec<String> = Vec::new();
    let mut current = String::new();
    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            if !current.is_empty() {
                paragraphs.push(std::mem::take(&mut current));
            }
            continue;
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(line);
    }
    if !current.is_empty() {
        paragraphs.push(current);
    }
    paragraphs.join("\n")
}

/// The comments above the fields of the classes in a header's text.
pub fn field_comments(header: &str) -> Vec<FieldComment> {
    let tokens = tokens(header);
    let mut reader = Reader { tokens: &tokens, i: 0, out: Vec::new() };
    reader.scope(&[]);
    reader.out
}

struct Reader<'a> {
    tokens: &'a [Token],
    i: usize,
    out: Vec<FieldComment>,
}

impl Reader<'_> {
    fn peek(&self, ahead: usize) -> Option<&Token> {
        self.tokens.get(self.i + ahead)
    }

    /// Past a `(`, `[`, `{` or `<` at `i` to after the one closing it (`<` only
    /// counts `<` and `>`); gives the tokens between.
    fn skip_balanced(&mut self) -> std::ops::Range<usize> {
        let (open, close) = match self.peek(0) {
            Some(t) if t.is("(") => ("(", ")"),
            Some(t) if t.is("[") => ("[", "]"),
            Some(t) if t.is("<") => ("<", ">"),
            _ => ("{", "}"),
        };
        let start = self.i + 1;
        let mut depth = 0;
        while let Some(t) = self.peek(0) {
            if t.is(open) {
                depth += 1;
            } else if t.is(close) {
                depth -= 1;
                if depth == 0 {
                    self.i += 1;
                    return start..self.i - 1;
                }
            }
            self.i += 1;
        }
        start..self.i
    }

    /// Past the next `;` outside brackets.
    fn skip_statement(&mut self) {
        while let Some(t) = self.peek(0) {
            if t.is(";") {
                self.i += 1;
                return;
            }
            if t.is("(") || t.is("[") || t.is("{") {
                self.skip_balanced();
            } else if t.is("}") {
                return;
            } else {
                self.i += 1;
            }
        }
    }

    /// A file or a namespace's body, to its `}` (or the end): namespaces and
    /// classes in it.
    fn scope(&mut self, path: &[String]) {
        while let Some(t) = self.peek(0).cloned() {
            match t {
                Token::Punct(p) if p == "}" => {
                    self.i += 1;
                    return;
                }
                Token::Punct(p) if p == "{" => {
                    self.skip_balanced();
                }
                Token::Ident(w) if w == "namespace" => {
                    self.i += 1;
                    let mut inner = path.to_vec();
                    while let Some(Token::Ident(name)) = self.peek(0).cloned() {
                        if name != "inline" {
                            inner.push(name);
                        }
                        self.i += 1;
                        if self.peek(0).is_some_and(|t| t.is("::")) {
                            self.i += 1;
                        }
                    }
                    if self.peek(0).is_some_and(|t| t.is("{")) {
                        self.i += 1;
                        self.scope(&inner);
                    } else {
                        self.skip_statement(); // namespace a = b;
                    }
                }
                Token::Ident(w) if w == "template" => {
                    self.i += 1;
                    if self.peek(0).is_some_and(|t| t.is("<")) {
                        self.skip_balanced();
                    }
                }
                Token::Ident(w) if matches!(w.as_str(), "class" | "struct" | "union" | "enum") => {
                    self.type_declaration(path);
                }
                _ => self.i += 1,
            }
        }
    }

    /// At `class`, `struct`, `union` or `enum`: a class's fields, if it has a
    /// body here; past it.
    fn type_declaration(&mut self, path: &[String]) {
        let is_enum = self.peek(0).is_some_and(|t| t.is_word("enum"));
        self.i += 1;
        let mut name = None;
        // Its name (the last of `a::B`), then to its body or the end.
        while let Some(t) = self.peek(0).cloned() {
            match t {
                Token::Punct(p) if p == "{" => break,
                Token::Punct(p) if p == ";" || p == "}" || p == "(" || p == ")" || p == "," || p == "=" => {
                    // A declaration (`class Door;`), or a field or parameter of
                    // that type (`struct Hit* hit;`): no body.
                    return;
                }
                Token::Punct(p) if p == "[" => {
                    self.skip_balanced(); // [[attributes]]
                }
                Token::Punct(p) if p == ":" => {
                    // Bases: to the body.
                    while self.peek(0).is_some_and(|t| !t.is("{") && !t.is(";")) {
                        if self.peek(0).is_some_and(|t| t.is("<") || t.is("(")) {
                            self.skip_balanced();
                        } else {
                            self.i += 1;
                        }
                    }
                }
                Token::Punct(p) if p == "<" => {
                    self.skip_balanced(); // a specialisation's arguments
                }
                Token::Ident(w) if w == "alignas" => {
                    self.i += 1;
                    if self.peek(0).is_some_and(|t| t.is("(")) {
                        self.skip_balanced();
                    }
                }
                Token::Ident(w) => {
                    if !matches!(w.as_str(), "final" | "class" | "struct") && !(name.is_some() && is_enum) {
                        name = Some(w);
                    }
                    self.i += 1;
                }
                _ => self.i += 1,
            }
        }
        if self.peek(0).is_none() {
            return;
        }
        if is_enum {
            self.skip_balanced();
            return;
        }
        let mut inner = path.to_vec();
        inner.push(name.unwrap_or_default());
        self.i += 1; // {
        self.class_body(&inner);
    }

    /// A class's body after its `{`, to after its `}`: the comments of its
    /// fields, and of the classes in it.
    fn class_body(&mut self, path: &[String]) {
        let class = path.iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join("::");
        let mut pending: Option<Vec<String>> = None;
        // The fields of the last declaration, for a `///<` after it.
        let mut last: Vec<String> = Vec::new();
        // Each field's comment, and `f.add("name", &Class::member)` seen.
        let mut found: Vec<(String, String)> = Vec::new();
        let mut adds: Vec<(String, String)> = Vec::new();
        while let Some(t) = self.peek(0).cloned() {
            match t {
                Token::Punct(p) if p == "}" => {
                    self.i += 1;
                    break;
                }
                Token::Doc(lines) => {
                    pending = Some(lines);
                    self.i += 1;
                }
                Token::DocAfter(lines) => {
                    let text = comment_text(&lines);
                    for field in &last {
                        if !text.is_empty() && !found.iter().any(|(f, _)| f == field) {
                            found.push((field.clone(), text.clone()));
                        }
                    }
                    last.clear();
                    self.i += 1;
                }
                Token::Ident(w) if matches!(w.as_str(), "public" | "private" | "protected") && self.peek(1).is_some_and(|t| t.is(":")) => {
                    self.i += 2;
                }
                Token::Ident(w) if matches!(w.as_str(), "class" | "struct" | "union" | "enum") => {
                    pending = None;
                    last.clear();
                    self.type_declaration(path);
                    // `struct Control { ... } current;`: left out, as the rest of it.
                    if self.peek(0).is_some_and(|t| !t.is("}")) {
                        self.skip_statement();
                    }
                }
                Token::Ident(w) if w == "template" => {
                    self.i += 1;
                    if self.peek(0).is_some_and(|t| t.is("<")) {
                        self.skip_balanced();
                    }
                }
                Token::Ident(w) if matches!(w.as_str(), "using" | "typedef" | "friend" | "static_assert" | "static") => {
                    // Not fields of an object; a `static` function's body may
                    // still add fields (`fields`).
                    pending = None;
                    last.clear();
                    let start = self.i;
                    self.member(&mut Vec::new());
                    adds.extend(adds_in(&self.tokens[start..self.i]));
                }
                Token::Punct(p) if p == ";" => self.i += 1,
                _ => {
                    let start = self.i;
                    let mut names = Vec::new();
                    self.member(&mut names);
                    adds.extend(adds_in(&self.tokens[start..self.i]));
                    if let Some(lines) = pending.take() {
                        let text = comment_text(&lines);
                        for field in &names {
                            if !text.is_empty() {
                                found.push((field.clone(), text.clone()));
                            }
                        }
                    }
                    last = names;
                }
            }
        }
        // A field `f.add` names otherwise than its member gets its member's comment.
        for (name, member) in adds {
            if found.iter().any(|(f, _)| *f == name) {
                continue;
            }
            if let Some((_, text)) = found.iter().find(|(f, _)| *f == member).cloned() {
                found.push((name, text));
            }
        }
        for (field, text) in found {
            self.out.push(FieldComment { class: class.clone(), field, text });
        }
    }

    /// One member of a class: past it (a function with its body, or a
    /// declaration to its `;`); puts in `names` the fields it declares, none
    /// for a function.
    fn member(&mut self, names: &mut Vec<String>) {
        // Within the declarator now: its name is the last word before `=`, `{`,
        // `[` or `:` (a bit field), or the `,` or `;` ending it.
        let mut name: Option<String> = None;
        let mut function = false;
        let mut in_initialiser = false;
        let mut angle = 0usize;
        while let Some(t) = self.peek(0).cloned() {
            match t {
                Token::Punct(p) if p == ";" => {
                    self.i += 1;
                    break;
                }
                Token::Punct(p) if p == "}" => break,
                Token::Punct(p) if p == "{" => {
                    if function {
                        // A body, or a constructor's `b{2}` before it.
                        self.skip_balanced();
                        if self.peek(0).is_some_and(|t| t.is("{")) || self.peek(0).is_some_and(|t| t.is(",")) {
                            continue;
                        }
                        // After a body, the member ended (a `;` may follow).
                        if self.peek(0).is_some_and(|t| t.is(";")) {
                            self.i += 1;
                        }
                        break;
                    }
                    // `float x{1.0f};`
                    if !in_initialiser {
                        names.extend(name.take());
                        in_initialiser = true;
                    }
                    self.skip_balanced();
                }
                Token::Punct(p) if p == "(" => {
                    if angle == 0 && !in_initialiser {
                        function = true;
                    }
                    self.skip_balanced();
                }
                Token::Punct(p) if p == "[" => {
                    if !in_initialiser && !function {
                        names.extend(name.take());
                        in_initialiser = true;
                    }
                    self.skip_balanced();
                }
                Token::Punct(p) if p == "<" && !in_initialiser => {
                    angle += 1;
                    self.i += 1;
                }
                Token::Punct(p) if p == ">" && !in_initialiser => {
                    angle = angle.saturating_sub(1);
                    self.i += 1;
                }
                Token::Punct(p) if (p == "=" || p == ":") && angle == 0 && !in_initialiser => {
                    if !function {
                        names.extend(name.take());
                    }
                    in_initialiser = true;
                    self.i += 1;
                }
                Token::Punct(p) if p == "," && angle == 0 => {
                    if !function && !in_initialiser {
                        names.extend(name.take());
                    }
                    in_initialiser = false;
                    name = None;
                    self.i += 1;
                }
                Token::Ident(w) if !in_initialiser && !is_keyword(&w) && angle == 0 => {
                    let after_scope = self.i > 0 && self.tokens[self.i - 1].is("::");
                    name = if after_scope { None } else { Some(w) };
                    // `nos::Entity`: a type, not the name.
                    if self.peek(1).is_some_and(|t| t.is("::")) {
                        name = None;
                    }
                    self.i += 1;
                }
                _ => self.i += 1,
            }
        }
        if !function && !in_initialiser {
            names.extend(name);
        }
        if function {
            names.clear();
        }
    }
}

/// Words that are never a field's name.
fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "const" | "constexpr" | "volatile" | "mutable" | "inline" | "unsigned" | "signed" | "long" | "short" | "int"
            | "float" | "double" | "bool" | "char" | "void" | "auto" | "typename" | "override" | "final" | "noexcept"
            | "virtual" | "explicit" | "operator" | "thread_local" | "extern" | "register"
    ) || word.starts_with(|c: char| c.is_ascii_digit())
}

/// Each `add("name", &Class::member` in `tokens`: (name, member).
fn adds_in(tokens: &[Token]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (i, t) in tokens.iter().enumerate() {
        if !t.is_word("add") {
            continue;
        }
        let rest = &tokens[i + 1..];
        let (Some(open), Some(Token::Str(name)), Some(comma), Some(amp)) = (rest.first(), rest.get(1), rest.get(2), rest.get(3)) else {
            continue;
        };
        if !(open.is("(") && comma.is(",") && amp.is("&")) {
            continue;
        }
        // `Class::member`, `ns::Class::member`: its last word.
        let mut member = None;
        let mut j = if rest.get(4).is_some_and(|t| t.is("::")) { 5 } else { 4 };
        while let Some(Token::Ident(word)) = rest.get(j) {
            member = Some(word.clone());
            if !rest.get(j + 1).is_some_and(|t| t.is("::")) {
                break;
            }
            j += 2;
        }
        if let Some(member) = member {
            found.push((name.clone(), member));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(header: &str) -> Vec<(String, String, String)> {
        field_comments(header).into_iter().map(|c| (c.class, c.field, c.text)).collect()
    }

    fn one(class: &str, field: &str, text: &str) -> (String, String, String) {
        (class.into(), field.into(), text.into())
    }

    #[test]
    fn as_a_program_it_writes_the_header_of_a_folder() {
        let dir = std::env::temp_dir().join(format!("nos_header_tool_run_{}", std::process::id()));
        let (headers, out) = (dir.join("src"), dir.join("out/made"));
        std::fs::create_dir_all(&headers).unwrap();
        std::fs::write(headers.join("Lamp.h"), "struct Lamp {\n    /// How far it lights.\n    float range;\n};\n").unwrap();
        let args = [headers.display().to_string(), out.display().to_string()];
        let written = run(&args).unwrap();
        assert_eq!(written, out.join(HEADER_NAME));
        assert!(std::fs::read_to_string(&written).unwrap().contains("\"How far it lights.\""));
        // Wrong arguments and a missing folder say what's wrong.
        assert!(run(&args[..1]).unwrap_err().contains("needs two folders"));
        let missing = [dir.join("none").display().to_string(), out.display().to_string()];
        assert!(run(&missing).unwrap_err().contains("can't read the folder"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_comment_above_a_field_is_its_tooltip() {
        let header = r#"
#pragma once
#include <nos/actor.hpp>

/// The class's own comment: not a field's.
class Door : public nos::Actor {
public:
    /// Degrees it opens.
    float angle = 95.0f;
    float speed = 140.0f; // a plain comment: none
    // A plain comment above: none.
    bool locked = false;
    /// A sound file or folder.
    std::string open_sound;

    static void fields(nos::Fields<Door>& f) {
        f.add("angle", &Door::angle).units(nos::Unit::Degrees);
    }

    /// Above a function: left out.
    void on_begin() override;

private:
    /// Fields that aren't shown get theirs too (harmless: f.add names none).
    nos::Transform closed;
};
"#;
        assert_eq!(
            of(header),
            [
                one("Door", "angle", "Degrees it opens."),
                one("Door", "open_sound", "A sound file or folder."),
                one("Door", "closed", "Fields that aren't shown get theirs too (harmless: f.add names none)."),
            ]
        );
    }

    #[test]
    fn lines_in_a_row_make_one_tooltip() {
        let header = "struct Notice {\n\
            ///   Several lines\n\
            /// make one,\n\
            ///\n\
            /// and an empty one starts another.\n\
            std::vector<std::string> lines;\n\
            /** A block\n  * comment, Javadoc style. */\n\
            std::string title = \"NOTICE\";\n\
            int count = 3; ///< After it, on its line.\n\
            /*** Not a doc comment. */ int plain;\n\
            /**/ int empty;\n\
        };";
        assert_eq!(
            of(header),
            [
                one("Notice", "lines", "Several lines make one,\nand an empty one starts another."),
                one("Notice", "title", "A block comment, Javadoc style."),
                one("Notice", "count", "After it, on its line."),
            ]
        );
    }

    #[test]
    fn odd_formatting_is_read_too() {
        let header = r#"
namespace game { namespace inner {
class  Lamp final:public nos::Actor,
    private Helper<int, 2>
{
  public :
    /// Shared by both.
    float a, b = 2;
    /// A template type with a comma.
    std::map<int, std::string> names { {1, "x"} };
    /// Its initialiser has braces, brackets and a raw string.
    std::string text = R"x(a "quoted" } ; text)x";
    /// An array of three.
    float colour[3] = {1, 0, 0};
    /// A bit field.
    unsigned flags : 3;
    /// Static: not an object's field.
    static constexpr bool ticks = false;
    /// A function's comment, not the next field's.
    Lamp() : a(1), b{2} { if (a < b) { a = '}'; } }
    int after_constructor;
    std::function<void(int)> callback; ///< A function type is still a field.
    struct Part { /// Inside a nested struct.
        int size; } part;
    enum class Mode { On, Off };
    /// After an enum.
    Mode mode = Mode::On;
};
} }
struct Forward;
struct Hit* last_hit;
"#;
        let mut found = of(header);
        found.sort();
        let mut wanted = vec![
            one("game::inner::Lamp", "a", "Shared by both."),
            one("game::inner::Lamp", "b", "Shared by both."),
            one("game::inner::Lamp", "names", "A template type with a comma."),
            one("game::inner::Lamp", "text", "Its initialiser has braces, brackets and a raw string."),
            one("game::inner::Lamp", "colour", "An array of three."),
            one("game::inner::Lamp", "flags", "A bit field."),
            one("game::inner::Lamp", "callback", "A function type is still a field."),
            one("game::inner::Lamp", "mode", "After an enum."),
            one("game::inner::Lamp::Part", "size", "Inside a nested struct."),
        ];
        wanted.sort();
        assert_eq!(found, wanted);
    }

    #[test]
    fn a_field_named_otherwise_than_its_member_gets_its_comment() {
        let header = r#"
class Camcorder : public nos::Actor {
public:
    /// Where the clock starts.
    std::string start_time;
    /// Said in code: both kept, code wins in the engine.
    std::string label;
    static void fields(nos::Fields<Camcorder>& f) {
        f.add("start", &Camcorder::start_time);
        f.add( "label" , & ::Camcorder :: label ).tooltip("In code.");
    }
};
"#;
        assert_eq!(
            of(header),
            [
                one("Camcorder", "start_time", "Where the clock starts."),
                one("Camcorder", "label", "Said in code: both kept, code wins in the engine."),
                one("Camcorder", "start", "Where the clock starts."),
            ]
        );
    }

    #[test]
    fn preprocessor_lines_strings_and_no_classes_do_no_harm() {
        let header = "#define FIELD(x) \\\n  /// not read \\\n  float x;\n\
            const char* text = \"class Fake { /// no\";\n\
            /// Outside a class: left out.\n\
            float loose;\n\
            class Unfinished { /// to the end\n int x;";
        assert_eq!(of(header), [one("Unfinished", "x", "to the end")]);
        // Windows line ends: a `\` still carries the define on, and comments read alike.
        let crlf = "#define FIELD(x) \\\r\n  class Fake { /// no \\\r\n  float x; };\r\n\
            class Lamp {\r\n  /// Read,\r\n  /// with CRLF.\r\n  float range;\r\n};\r\n";
        assert_eq!(of(crlf), [one("Lamp", "range", "Read, with CRLF.")]);
        assert!(of("").is_empty());
        assert!(of("class").is_empty());
        assert!(of("}}}{{{").is_empty());
    }

    #[test]
    fn the_header_written_is_cpp_with_the_text_escaped() {
        let comments = [
            FieldComment { class: "Door".into(), field: "angle".into(), text: "95° \"wide\"?\\\nnext".into() },
        ];
        let header = cpp_header(&comments);
        assert!(header.contains("static FieldComments game_field_comments(int)"));
        assert!(header.contains(r#"{"Door", "angle", "95\302\260 \"wide\"\?\\\nnext"},"#), "{header}");
        assert!(cpp_header(&[]).contains("return {};"), "no comments: none");

        // Written into a folder, from files.
        let dir = std::env::temp_dir().join(format!("nos_header_tool_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Door.h"), "class Door { /// Opens.\n float angle; };").unwrap();
        std::fs::write(dir.join("notes.txt"), "class Not { /// read\n int x; };").unwrap();
        let headers = headers_in(&dir).unwrap();
        assert_eq!(headers, [dir.join("Door.h")]);
        let written = write_field_comments(&headers, &dir).unwrap();
        assert_eq!(written, dir.join(HEADER_NAME));
        assert!(std::fs::read_to_string(&written).unwrap().contains(r#"{"Door", "angle", "Opens."},"#));
        assert!(write_field_comments(&[dir.join("Gone.h")], &dir).unwrap_err().to_string().contains("Gone.h"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
