//! The errors, warnings and notes in what a build of a game's C++ says, each
//! with its file and line where it has one, for the editor's list (Unreal: the
//! Message Log's compiler messages, read from UnrealBuildTool's output).
//!
//! Read: Visual C++'s compiler and linker (`file(line,column): error C2065:
//! ...`, `Keypad.obj : error LNK2019: ...`, the indented notes under an error),
//! MSBuild's (`error MSB8066: ...`, the ` [project.vcxproj]` it adds left out),
//! CMake's (`CMake Error at file:line (command):` and the indented lines under
//! it), the engine's header tool (`nos_header_tool: ...`), and GCC's and
//! Clang's (`file:line:column: error: ...`). Anything else is only output.

use std::path::{Path, PathBuf};

/// How bad a message is (Unreal: `EMessageSeverity`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Error,
    Warning,
    /// More about the message before it ("see declaration of ..."), or
    /// something only to know.
    Note,
}

/// One error, warning or note of a build.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BuildMessage {
    pub severity: Severity,
    /// The file it's about, if it names one (absolute where the build said
    /// it relative to the game's folder).
    pub file: Option<PathBuf>,
    /// Its line in the file, from 1.
    pub line: Option<u32>,
    pub column: Option<u32>,
    /// The tool's code for it (`C2065`, `LNK2019`, `MSB8066`), or "".
    pub code: String,
    pub text: String,
}

impl BuildMessage {
    fn new(severity: Severity, code: &str, text: impl Into<String>) -> Self {
        Self { severity, file: None, line: None, column: None, code: code.to_string(), text: text.into() }
    }

    /// Where it is, as a list shows it: `Door.cpp(42)`, `CMakeLists.txt(12)`,
    /// `Door.cpp`, or "" if it names no file.
    pub fn place(&self) -> String {
        let Some(file) = &self.file else { return String::new() };
        let name = file.file_name().map_or_else(|| file.display().to_string(), |n| n.to_string_lossy().into_owned());
        match self.line {
            Some(line) => format!("{name}({line})"),
            None => name,
        }
    }
}

/// Reads a build's output line by line ([`feed`](Self::feed)) into
/// [`BuildMessage`]s, as it comes; a CMake message and an indented note span
/// several lines, so what's still open comes out with [`finish`](Self::finish).
#[derive(Debug, Default)]
pub struct MessageParser {
    /// The game's folder: CMake names files relative to it.
    base: Option<PathBuf>,
    /// A CMake message whose lines are still coming.
    cmake: Option<CMakeMessage>,
    /// An indented place on a line of its own (Visual C++'s notes): its text
    /// is on the next line.
    place: Option<(PathBuf, u32, Option<u32>)>,
}

#[derive(Debug)]
struct CMakeMessage {
    message: BuildMessage,
    lines: Vec<String>,
    /// In its "Call Stack" part, which isn't its text.
    call_stack: bool,
}

impl MessageParser {
    /// A parser for a build of the game in `base` (where its CMakeLists.txt is).
    pub fn new(base: impl Into<PathBuf>) -> Self {
        Self { base: Some(base.into()), ..Self::default() }
    }

    /// The messages that end with this line (or begin and end on it).
    pub fn feed(&mut self, line: &str) -> Vec<BuildMessage> {
        let line = line.trim_end_matches(['\r', '\n']);
        let mut out = Vec::new();
        if let Some(open) = &mut self.cmake {
            let indented = line.starts_with("  ");
            if line.trim().is_empty() || (indented && open.call_stack) {
                return out;
            }
            if indented {
                open.lines.push(line.trim().to_string());
                return out;
            }
            if line.starts_with("Call Stack") {
                open.call_stack = true;
                return out;
            }
            out.extend(self.end_cmake());
        }
        if let Some((file, number, column)) = self.place.take() {
            if !line.trim().is_empty() {
                let mut note = BuildMessage::new(Severity::Note, "", line.trim());
                (note.file, note.line, note.column) = (Some(file), Some(number), column);
                out.push(note);
                return out;
            }
        }
        if let Some(open) = self.cmake_start(line) {
            match open {
                Ok(message) => out.push(message),
                Err(open) => self.cmake = Some(open),
            }
            return out;
        }
        if let Some(message) = header_tool(line).or_else(|| self.located(line)).or_else(|| from_tool(line)) {
            out.push(message);
        }
        out
    }

    /// What's still open at the end of the output.
    pub fn finish(&mut self) -> Vec<BuildMessage> {
        self.place = None;
        self.end_cmake().into_iter().collect()
    }

    fn end_cmake(&mut self) -> Option<BuildMessage> {
        let open = self.cmake.take()?;
        let mut message = open.message;
        message.text = open.lines.join(" ");
        Some(message)
    }

    /// A file as the build named it, made absolute against the game's folder.
    fn file(&self, name: &str) -> PathBuf {
        let path = PathBuf::from(name.trim());
        match &self.base {
            Some(base) if path.is_relative() && !looks_absolute(name) => base.join(path),
            _ => path,
        }
    }

    /// `CMake Error at file:line (command):` (its text on the indented lines
    /// under it), `CMake Warning (dev) at ...`, `CMake Error in file:`, or
    /// `CMake Error: text` on one line (given at once: `Ok`).
    fn cmake_start(&self, line: &str) -> Option<Result<BuildMessage, CMakeMessage>> {
        const KINDS: [(&str, Severity); 5] = [
            ("Error", Severity::Error),
            ("Deprecation Error", Severity::Error),
            ("Warning (dev)", Severity::Warning),
            ("Deprecation Warning", Severity::Warning),
            ("Warning", Severity::Warning),
        ];
        let rest = line.strip_prefix("CMake ")?;
        let (kind, severity) = KINDS.into_iter().find(|(kind, _)| rest.starts_with(kind))?;
        let after = &rest[kind.len()..];
        let mut message = BuildMessage::new(severity, "", "");
        if let Some(place) = after.strip_prefix(" at ").or_else(|| after.strip_prefix(" in ")) {
            let place = place.trim_end().trim_end_matches(':');
            // `file:line (command)`, or `file` alone.
            let place = place.rsplit_once(" (").map_or(place, |(place, _)| place);
            match place.rsplit_once(':').filter(|(_, n)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
                Some((file, number)) => (message.file, message.line) = (Some(self.file(file)), number.parse().ok()),
                None => message.file = Some(self.file(place)),
            }
            return Some(Err(CMakeMessage { message, lines: Vec::new(), call_stack: false }));
        }
        message.text = after.strip_prefix(": ")?.trim().to_string();
        Some(Ok(message))
    }

    /// `file(line[,column]): error C2065: text` (Visual C++), its indented
    /// note's place on a line of its own, or `file:line:column: error: text`
    /// (GCC, Clang).
    fn located(&mut self, line: &str) -> Option<BuildMessage> {
        let line = without_project(line);
        if let Some((file, number, column, rest)) = msvc_place(line) {
            if rest.trim().is_empty() {
                // The note's text is on the next line.
                self.place = Some((self.file(file), number, column));
                return None;
            }
            let mut message = severity_and_text(rest)?;
            (message.file, message.line, message.column) = (Some(self.file(file)), Some(number), column);
            return Some(message);
        }
        let (file, number, column, rest) = gcc_place(line)?;
        let mut message = severity_and_text(rest)?;
        (message.file, message.line, message.column) = (Some(self.file(file)), Some(number), Some(column));
        Some(message)
    }
}

/// Every message in a whole build's output, each once (MSBuild may say one
/// twice), in order.
pub fn parse_output(output: &str, base: &Path) -> Vec<BuildMessage> {
    let mut parser = MessageParser::new(base);
    let mut found: Vec<BuildMessage> = Vec::new();
    let said = output.lines().flat_map(|line| parser.feed(line)).collect::<Vec<_>>();
    for message in said.into_iter().chain(parser.finish()) {
        if !found.contains(&message) {
            found.push(message);
        }
    }
    found
}

/// `nos_header_tool: text`, which names no line.
fn header_tool(line: &str) -> Option<BuildMessage> {
    let text = line.trim_start().strip_prefix("nos_header_tool: ")?;
    Some(BuildMessage::new(Severity::Error, "", format!("The header tool: {}", text.trim())))
}

/// `origin : error LNK2019: text` (a linker's, MSBuild's, the compiler's own:
/// no line), only with a tool's code, so ordinary output isn't taken for one.
fn from_tool(line: &str) -> Option<BuildMessage> {
    let line = without_project(line);
    let (origin, rest) = line.split_once(" : ")?;
    let mut message = severity_and_text(rest).filter(|m| !m.code.is_empty())?;
    let origin = origin.trim();
    // A file the linker names (an .obj, the .dll) is no place to open.
    message.text = format!("{origin}: {}", message.text);
    Some(message)
}

/// `error C2065: text`, `fatal error LNK1120: text`, `warning C4100: text`,
/// `command line warning D9025: text`, `note: text`, `error: text`.
fn severity_and_text(rest: &str) -> Option<BuildMessage> {
    let (head, text) = rest.trim_start().split_once(": ")?;
    let mut words: Vec<&str> = head.split_whitespace().collect();
    let code = match words.last() {
        Some(last) if is_code(last) => words.pop().unwrap_or_default(),
        _ => "",
    };
    let kind = words.last()?.to_ascii_lowercase();
    let severity = match kind.as_str() {
        "error" => Severity::Error,
        "warning" => Severity::Warning,
        "note" | "message" | "info" => Severity::Note,
        _ => return None,
    };
    // Only the tools' own words come before it ("fatal", "command line").
    if words.len() > 3 {
        return None;
    }
    Some(BuildMessage::new(severity, code, text.trim()))
}

/// A tool's code for a message: letters, then digits (`C2065`, `LNK2019`, `MSB8066`, `D9025`).
fn is_code(word: &str) -> bool {
    let letters = word.chars().take_while(char::is_ascii_uppercase).count();
    let digits = word.chars().skip(letters).take_while(char::is_ascii_digit).count();
    letters >= 1 && digits >= 3 && letters + digits == word.len()
}

/// The line without the ` [C:\...\Game.vcxproj]` MSBuild puts at its end.
fn without_project(line: &str) -> &str {
    let trimmed = line.trim_end();
    if trimmed.ends_with(".vcxproj]") || trimmed.ends_with("proj]") {
        if let Some(at) = trimmed.rfind(" [") {
            return &trimmed[..at];
        }
    }
    trimmed
}

/// `C:\a\b.cpp` or `/a/b.cpp`: absolute on any system (CMake gives `D:/...`).
fn looks_absolute(name: &str) -> bool {
    let name = name.trim();
    let bytes = name.as_bytes();
    name.starts_with('/') || name.starts_with('\\') || (bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
}

/// Visual C++'s place: `file(line)` or `file(line,column)`, then `:`; gives
/// the file, line, column and what follows the `:`. The first such place on
/// the line (a folder may have brackets of its own, `Program Files (x86)`).
fn msvc_place(line: &str) -> Option<(&str, u32, Option<u32>, &str)> {
    let mut from = 0;
    while let Some(open) = line[from..].find('(').map(|i| from + i) {
        from = open + 1;
        let Some(close) = line[open..].find(')').map(|i| open + i) else { break };
        let inside = &line[open + 1..close];
        let (number, column) = inside.split_once(',').map_or((inside, None), |(l, c)| (l, Some(c)));
        let after = &line[close + 1..];
        let (Ok(number), Some(rest)) = (number.trim().parse::<u32>(), after.strip_prefix(':')) else { continue };
        let column = match column.map(|c| c.trim().parse::<u32>()) {
            Some(Ok(c)) => Some(c),
            Some(Err(_)) => continue,
            None => None,
        };
        let file = line[..open].trim();
        if file.is_empty() {
            continue;
        }
        return Some((file, number, column, rest));
    }
    None
}

/// GCC's and Clang's place: `file:line:column: `; gives the file, line,
/// column and what follows.
fn gcc_place(line: &str) -> Option<(&str, u32, u32, &str)> {
    for (at, _) in line.match_indices(':') {
        // `C:` of a drive isn't the end of the file's name.
        if at <= 1 {
            continue;
        }
        let mut parts = line[at + 1..].splitn(3, ':');
        let (Some(number), Some(column), Some(rest)) = (parts.next(), parts.next(), parts.next()) else { continue };
        if let (Ok(number), Ok(column)) = (number.parse::<u32>(), column.parse::<u32>()) {
            return Some((&line[..at], number, column, rest));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = r"D:\code\custom-engine\target\s125\proj";

    fn parse(output: &str) -> Vec<BuildMessage> {
        parse_output(output, Path::new(BASE))
    }

    /// Visual C++ 14.51 through MSBuild 18.8 (CMake's Visual Studio 18 2026
    /// generator), as it built a copy of the Apartment with mistakes put in
    /// (session 125): an error with its notes, warnings, the progress lines.
    const MSVC: &str = r"MSBuild version 18.8.2+ce25c0108 for .NET Framework

  Checking File Globs
  1>Checking Build System
  Reading the /// comments above Apartment's fields
  Building Custom Rule D:/code/custom-engine/target/s125/proj/CMakeLists.txt
  Camcorder.cpp
  Door.cpp
D:\code\custom-engine\target\s125\proj\src\Door.cpp(5,40): warning C4100: 'count': unreferenced parameter [D:\code\custom-engine\target\s125\build\Apartment.vcxproj]
D:\code\custom-engine\target\s125\proj\src\Door.cpp(9,9): warning C4189: 'unused_here': local variable is initialized but not referenced [D:\code\custom-engine\target\s125\build\Apartment.vcxproj]
D:\code\custom-engine\target\s125\proj\src\Keypad.cpp(4,34): error C2440: '<function-style-cast>': cannot convert from 'initializer list' to 'nos::Vec3' [D:\code\custom-engine\target\s125\build\Apartment.vcxproj]
      D:\code\custom-engine\target\s125\proj\src\Keypad.cpp(4,34):
      'nos::Vec3::Vec3': function does not take 2 arguments
          D:\code\custom-engine\target\s125\proj\src\Keypad.cpp(4,34):
          while trying to match the argument list '(float, float)'

  Generating Code...
D:\code\custom-engine\target\s125\proj\src\Door.cpp(7,5): error C2065: 'door_speed_typo': undeclared identifier [D:\code\custom-engine\target\s125\build\Apartment.vcxproj]
";

    #[test]
    fn visual_cpp_errors_warnings_and_notes_have_their_file_and_line() {
        let found = parse(MSVC);
        let src = Path::new(BASE).join("src");
        let short: Vec<(Severity, String, &str, &str)> =
            found.iter().map(|m| (m.severity, m.place(), m.code.as_str(), m.text.as_str())).collect();
        assert_eq!(
            short,
            [
                (Severity::Warning, "Door.cpp(5)".into(), "C4100", "'count': unreferenced parameter"),
                (Severity::Warning, "Door.cpp(9)".into(), "C4189", "'unused_here': local variable is initialized but not referenced"),
                (Severity::Error, "Keypad.cpp(4)".into(), "C2440", "'<function-style-cast>': cannot convert from 'initializer list' to 'nos::Vec3'"),
                (Severity::Note, "Keypad.cpp(4)".into(), "", "'nos::Vec3::Vec3': function does not take 2 arguments"),
                (Severity::Note, "Keypad.cpp(4)".into(), "", "while trying to match the argument list '(float, float)'"),
                (Severity::Error, "Door.cpp(7)".into(), "C2065", "'door_speed_typo': undeclared identifier"),
            ]
        );
        assert_eq!(found[0].file.as_deref(), Some(src.join("Door.cpp").as_path()));
        assert_eq!((found[0].line, found[0].column), (Some(5), Some(40)));
    }

    #[test]
    fn the_command_lines_compiler_and_gcc_say_it_their_way() {
        let found = parse(
            "C:\\Program Files (x86)\\Game\\src\\Lamp.cpp(12): fatal error C1083: Cannot open include file: 'nope.h': No such file or directory\n\
             src/Lamp.cpp:3:10: error: 'nope.h' file not found\n\
             C:\\Game\\src\\Lamp.h:8:1: warning: unused variable 'x' [-Wunused-variable]\n",
        );
        assert_eq!(found.len(), 3, "{found:#?}");
        assert_eq!(found[0].file.as_deref(), Some(Path::new(r"C:\Program Files (x86)\Game\src\Lamp.cpp")));
        assert_eq!((found[0].severity, found[0].line, found[0].column), (Severity::Error, Some(12), None));
        assert_eq!(found[0].code, "C1083");
        assert_eq!(found[1].file.as_deref(), Some(Path::new(BASE).join("src/Lamp.cpp").as_path()), "relative to the game");
        assert_eq!((found[1].line, found[1].column), (Some(3), Some(10)));
        assert_eq!(found[2].file.as_deref(), Some(Path::new(r"C:\Game\src\Lamp.h")));
        assert_eq!(found[2].severity, Severity::Warning);
    }

    /// The linker, as it linked that copy with a function declared and
    /// never written (session 125): no line to go to.
    #[test]
    fn linker_errors_name_their_object_and_no_line() {
        let found = parse(r#"     Creating library D:/code/custom-engine/target/s125/build/RelWithDebInfo/Apartment.lib and object D:/code/custom-engine/target/s125/build/RelWithDebInfo/Apartment.exp
Keypad.obj : error LNK2019: unresolved external symbol "float __cdecl never_defined_anywhere(float)" (?never_defined_anywhere@@YAMM@Z) referenced in function "public: virtual void __cdecl Keypad::on_begin(void)" (?on_begin@Keypad@@UEAAXXZ) [D:\code\custom-engine\target\s125\build\Apartment.vcxproj]
D:\code\custom-engine\target\s125\proj\Binaries\Apartment.dll : fatal error LNK1120: 1 unresolved externals [D:\code\custom-engine\target\s125\build\Apartment.vcxproj]
cl : command line warning D9025: overriding '/W3' with '/W4'
"#);
        assert_eq!(found.len(), 3, "{found:#?}");
        assert_eq!((found[0].severity, found[0].code.as_str(), found[0].file.as_ref()), (Severity::Error, "LNK2019", None));
        assert!(found[0].text.starts_with("Keypad.obj: unresolved external symbol \"float __cdecl"), "{}", found[0].text);
        assert!(found[0].text.ends_with("(?on_begin@Keypad@@UEAAXXZ)"), "the project left out: {}", found[0].text);
        assert_eq!((found[1].code.as_str(), found[1].text.as_str()), ("LNK1120", r"D:\code\custom-engine\target\s125\proj\Binaries\Apartment.dll: 1 unresolved externals"));
        assert_eq!((found[2].severity, found[2].code.as_str()), (Severity::Warning, "D9025"));
    }

    /// CMake 4.3.1 (Visual Studio's), session 125: `nos_add_game` given a
    /// folder with no .cpp files; warnings of a small project's.
    #[test]
    fn cmake_messages_take_their_indented_lines() {
        let found = parse(
            "-- Selecting Windows SDK version 10.0.26100.0 to target Windows 10.0.26300.
CMake Error at D:/code/custom-engine/crates/nos_engine/cmake/NosGame.cmake:42 (message):
  nos_add_game(Apartment): there are no .cpp files in
  D:/code/custom-engine/target/s125/proj/source_typo
Call Stack (most recent call first):
  CMakeLists.txt:12 (nos_add_game)

-- Configuring incomplete, errors occurred!
CMake Warning at CMakeLists.txt:3 (message):
  Apartment: FMOD was not found, sounds are off

-- Configuring done (0.4s)

CMake Warning (dev) at CMakeLists.txt:4 (message):
  for the author
This warning is for project developers.  Use -Wno-dev to suppress it.

-- Generating done (0.1s)
CMake Error: The source directory \"D:/code/custom-engine/target/s125/nothere\" does not exist.
Specify --help for usage, or press the help button on the CMake GUI.
",
        );
        let short: Vec<(Severity, String, &str)> = found.iter().map(|m| (m.severity, m.place(), m.text.as_str())).collect();
        assert_eq!(
            short,
            [
                (
                    Severity::Error,
                    "NosGame.cmake(42)".into(),
                    "nos_add_game(Apartment): there are no .cpp files in D:/code/custom-engine/target/s125/proj/source_typo"
                ),
                (Severity::Warning, "CMakeLists.txt(3)".into(), "Apartment: FMOD was not found, sounds are off"),
                (Severity::Warning, "CMakeLists.txt(4)".into(), "for the author"),
                (Severity::Error, String::new(), "The source directory \"D:/code/custom-engine/target/s125/nothere\" does not exist."),
            ]
        );
        assert_eq!(found[0].file.as_deref(), Some(Path::new("D:/code/custom-engine/crates/nos_engine/cmake/NosGame.cmake")));
        assert_eq!(found[1].file.as_deref(), Some(Path::new(BASE).join("CMakeLists.txt").as_path()), "relative to the game");
    }

    /// The engine's header tool, as it said it in session 125, and MSBuild's
    /// line when a step of the build fails.
    #[test]
    fn the_header_tool_and_msbuild_say_what_failed() {
        let found = parse(r"nos_header_tool: can't read the folder D:\nowhere\src: The system cannot find the path specified. (os error 3)
C:\Program Files\Microsoft Visual Studio\18\Community\MSBuild\Microsoft\VC\v180\Microsoft.CppCommon.targets(254,5): error MSB8066: Custom build for 'D:\game\build\CMakeFiles\nos_field_comments.h.rule' exited with code 1. [D:\game\build\Game.vcxproj]
");
        assert_eq!(found.len(), 2, "{found:#?}");
        assert_eq!(found[0].severity, Severity::Error);
        assert_eq!(found[0].text, r"The header tool: can't read the folder D:\nowhere\src: The system cannot find the path specified. (os error 3)");
        assert_eq!((found[1].code.as_str(), found[1].line), ("MSB8066", Some(254)));
    }

    #[test]
    fn ordinary_output_isnt_a_message_and_one_said_twice_is_listed_once() {
        let twice = "D:\\g\\src\\A.cpp(1,1): warning C4100: 'x': unreferenced parameter [D:\\g\\build\\G.vcxproj]\n";
        let found = parse(&format!(
            "  Door.cpp\n  1>Checking Build System\n-- Build files have been written to: D:/g/build\nBuild succeeded: 0 error(s)\n\
             Note: this is only talk\n{twice}{twice}"
        ));
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].code, "C4100");
    }

    #[test]
    fn a_message_fed_line_by_line_comes_when_it_ends() {
        let mut parser = MessageParser::new(BASE);
        assert!(parser.feed("CMake Error at CMakeLists.txt:12 (nos_add_game):").is_empty());
        assert!(parser.feed("  the first line").is_empty());
        let ended = parser.finish();
        assert_eq!(ended.len(), 1);
        assert_eq!(ended[0].text, "the first line");
    }
}
