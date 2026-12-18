//! A C++ game built as a library of its own, `Binaries/Name.dll` beside its
//! `project.ron` (`libName.so` on Linux), with the engine's `cmake/NosGame.cmake`:
//! the editor and the game's exe load it, as Unreal loads a project's game module.
//! Guide: `docs/manual/Cpp.md`.
//!
//! What the library gives the engine (`engine.h`; `NOS_GAME_CLASSES` makes it):
//! the API version it was built with, checked before anything else of it is
//! called; how it was built; its classes; and what went wrong making them. Every
//! way it can fail is said in words, never a crash. The version is the only
//! guard: it goes up with any change to what `engine.h` shares (its structs, its
//! enum numbers, `NosClass`, `NosApi`), not only the function table.
//!
//! A copy of the file is loaded, from the system's temp folder, so the game's C++
//! can be built again while the editor runs (Windows locks a library that's
//! loaded). It stays loaded until the program ends: its classes' tables are the
//! engine's from then on.

use std::{
    ffi::{c_char, CStr},
    fmt, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU32, Ordering},
        Mutex,
    },
    time::SystemTime,
};

use bevy::prelude::*;

use super::cpp::{CppGameEntry, NOS_API_VERSION};

/// `nos_game_build`'s answer for a release build (`engine.h`).
pub const NOS_GAME_BUILD_RELEASE: u32 = 0;
/// And for a debug build: Visual C++'s debug runtime, a CMake Debug build.
pub const NOS_GAME_BUILD_DEBUG: u32 = 1;

/// The folder of a project's built C++, beside its `project.ron`.
pub const BINARIES_DIR: &str = "Binaries";

/// How a game's library was built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CppBuild {
    Release,
    Debug,
}

/// A C++ game's library, loaded.
#[derive(Clone, Debug)]
pub struct CppGameLibrary {
    /// The file it was loaded from (a copy of it was loaded).
    pub file: PathBuf,
    pub build: CppBuild,
    /// Its classes' names, as the editor shows them.
    pub classes: Vec<String>,
    /// Something to know though it works: a debug build in a release engine.
    pub note: Option<String>,
    pub(crate) entry: CppGameEntry,
}

/// A C++ game's library that couldn't be loaded, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CppGameError {
    pub file: PathBuf,
    pub message: String,
}

impl fmt::Display for CppGameError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Couldn't load the game's C++ ({}): {}", self.file.display(), self.message)
    }
}

impl std::error::Error for CppGameError {}

/// Each C++ game library the app tried to load
/// ([`CppAppExt::load_cpp_game`](super::cpp::CppAppExt::load_cpp_game)) and how
/// it went, in that order, for the editor to show.
#[derive(Resource, Default, Debug)]
pub struct CppGameLibraries(pub Vec<Result<CppGameLibrary, CppGameError>>);

/// Where the running project's C++ library called `name` is built: in
/// `Binaries/` beside its `project.ron`, `Name.dll` on Windows (`libName.so` on
/// Linux), as `nos_add_game(Name ...)` in its `CMakeLists.txt` makes it. Unreal:
/// `FModuleManager::GetModuleFilename`.
pub fn cpp_game_file(name: &str) -> PathBuf {
    let project = crate::asset_root().parent().map(Path::to_path_buf).unwrap_or_default();
    let file = format!("{}{name}{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX);
    project.join(BINARIES_DIR).join(file)
}

/// One file loaded (or tried) in this program, as it was then.
struct Tried {
    file: PathBuf,
    stamp: (Option<SystemTime>, u64),
    result: Result<CppGameLibrary, String>,
}

/// Every library loaded so far: the same file, unchanged, isn't loaded twice.
static TRIED: Mutex<Vec<Tried>> = Mutex::new(Vec::new());

/// Loads the C++ game library `file` (a copy of it) and checks it: its API
/// version first, then how it was built and its classes. The same file loaded
/// again, unchanged, gives the same library (or the same error). Unreal:
/// `FModuleManager::LoadModuleWithFailureReason`.
pub fn load_cpp_game_library(file: &Path) -> Result<CppGameLibrary, CppGameError> {
    let fail = |message: String| CppGameError { file: file.to_path_buf(), message };
    let metadata = std::fs::metadata(file).map_err(|e| {
        fail(match e.kind() {
            io::ErrorKind::NotFound => {
                "it isn't there. Build the game's C++ first, with its CMakeLists.txt".to_string()
            }
            _ => format!("it can't be read: {e}"),
        })
    })?;
    let stamp = (metadata.modified().ok(), metadata.len());
    let mut tried = TRIED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(earlier) = tried.iter().find(|t| t.file == file && t.stamp == stamp) {
        return earlier.result.clone().map_err(fail);
    }
    let copy = copy_to_load(file).map_err(|e| fail(format!("it couldn't be copied to be loaded: {e}")))?;
    let opened = open(&copy, file.parent().unwrap_or(Path::new(".")));
    if opened.is_err() {
        let _ = std::fs::remove_file(&copy);
    }
    let result = opened.and_then(|library| {
        // SAFETY: these are the functions engine.h gives these names to, with
        // these signatures; the library stays loaded for good (`open`).
        let exports = unsafe {
            Exports {
                api_version: export(library, b"nos_game_api_version\0"),
                build: export(library, b"nos_game_build\0"),
                classes: export(library, b"nos_game_classes\0"),
                error: export(library, b"nos_game_error\0"),
            }
        };
        check(&exports, cfg!(debug_assertions))
    });
    let result = result.map(|(build, classes, note, entry)| CppGameLibrary {
        file: file.to_path_buf(),
        build,
        classes,
        note,
        entry,
    });
    tried.push(Tried { file: file.to_path_buf(), stamp, result: result.clone() });
    result.map_err(fail)
}

/// Copies `file` into a folder of the system's temp folder, under a name of its
/// own, for loading; first clears copies earlier runs left there: not those
/// still loaded by a running program, nor any made in the last few seconds
/// (another program starting at the same time may be about to load it).
fn copy_to_load(file: &Path) -> io::Result<PathBuf> {
    static COPIES: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join("nos_game_code");
    std::fs::create_dir_all(&dir)?;
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let extension = file.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    let ours = format!("{stem}-{}-", std::process::id());
    for entry in std::fs::read_dir(&dir)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(&format!("{stem}-")) && !name.starts_with(&ours) && !made_lately(&entry) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let copy = dir.join(format!("{ours}{}.{extension}", COPIES.fetch_add(1, Ordering::Relaxed)));
    std::fs::copy(file, &copy)?;
    Ok(copy)
}

/// Whether a copy was made in the last few seconds. Its creation time: a copy
/// keeps the original's time of change on Windows.
fn made_lately(entry: &std::fs::DirEntry) -> bool {
    const LATELY: std::time::Duration = std::time::Duration::from_secs(10);
    let Ok(metadata) = entry.metadata() else { return true };
    let made = metadata.created().or_else(|_| metadata.modified());
    made.ok().and_then(|made| made.elapsed().ok()).is_none_or(|age| age < LATELY)
}

/// Loads the library at `copy`, for good. The libraries it needs are looked for
/// in `beside` (the original's folder, `Binaries/`: a game ships its own
/// there), then where Windows' own safe search looks: the exe's folder and
/// System32 (not the PATH).
fn open(copy: &Path, beside: &Path) -> Result<&'static libloading::Library, String> {
    // SAFETY: loading runs the library's start-up code (its global objects'
    // constructors), which is the game's own.
    #[cfg(windows)]
    let library = {
        use libloading::os::windows::{Library, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS};
        search_in(beside);
        unsafe { Library::load_with_flags(copy, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS) }.map(libloading::Library::from)
    };
    #[cfg(not(windows))]
    let library = {
        let _ = beside;
        unsafe { libloading::Library::new(copy) }
    };
    match library {
        Ok(library) => Ok(Box::leak(Box::new(library))),
        Err(error) => Err(load_error(&error)),
    }
}

/// Adds `folder` to where libraries loaded with
/// `LOAD_LIBRARY_SEARCH_DEFAULT_DIRS` look for the libraries they need, for the
/// rest of the program (Windows' `AddDllDirectory`).
#[cfg(windows)]
fn search_in(folder: &Path) {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn AddDllDirectory(new_directory: *const u16) -> *mut std::ffi::c_void;
    }
    let Ok(folder) = std::path::absolute(folder) else { return };
    let wide: Vec<u16> = folder.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: a NUL-terminated absolute path; a null result (no such folder)
    // only means nothing more is searched.
    unsafe { AddDllDirectory(wide.as_ptr()) };
}

/// Why the system couldn't load a library, in words.
fn load_error(error: &libloading::Error) -> String {
    let code = std::error::Error::source(error)
        .and_then(|source| source.downcast_ref::<io::Error>())
        .and_then(io::Error::raw_os_error);
    match code {
        // Windows' ERROR_BAD_EXE_FORMAT.
        Some(193) => "it isn't a library this computer can load (not a DLL, or not built for 64-bit x64)".to_string(),
        // ERROR_MOD_NOT_FOUND: the file is there, so it's one it needs.
        Some(126) => "a DLL it needs wasn't found. One the game ships goes in Binaries/ beside it; a debug \
                      build also needs Visual Studio's debug runtime, which players don't have"
            .to_string(),
        // ERROR_PROC_NOT_FOUND.
        Some(127) => "a library it needs doesn't have a function it uses (another version of it?)".to_string(),
        // ERROR_DLL_INIT_FAILED: a global object's constructor that throws
        // gives this too, and leaves Visual C++'s runtime half started, so the
        // program may not close cleanly (tried, session 123).
        Some(1114) => "it failed as it started: a global object's constructor threw an exception, or its DllMain \
                       said no. Fix it and start again: this program may not close cleanly"
            .to_string(),
        _ => format!("it couldn't be loaded: {error}"),
    }
}

/// An export of `library` by `name` (NUL-terminated), if it has one.
///
/// # Safety
/// `T` must be the signature `engine.h` gives that name.
unsafe fn export<T: Copy>(library: &'static libloading::Library, name: &[u8]) -> Option<T> {
    unsafe { library.get::<T>(name) }.ok().map(|symbol| *symbol)
}

/// What a game's library gives, each if it's there.
struct Exports {
    api_version: Option<extern "C" fn() -> u32>,
    build: Option<extern "C" fn() -> u32>,
    classes: Option<CppGameEntry>,
    error: Option<extern "C" fn() -> *const c_char>,
}

/// Checks a library's exports, in the engine (`engine_debug`: a build with debug
/// checks): how it was built, its classes' names, a note, and its classes' entry.
/// Nothing but the version is called before the version matches: a library of
/// another version may lay out `NosClass`, its values or its numbers otherwise.
fn check(exports: &Exports, engine_debug: bool) -> Result<(CppBuild, Vec<String>, Option<String>, CppGameEntry), String> {
    let Some(classes) = exports.classes else {
        return Err("it isn't a game's library: it has no nos_game_classes (NOS_GAME_CLASSES, in one of the \
                    game's .cpp files, makes it)"
            .to_string());
    };
    let Some(api_version) = exports.api_version else {
        return Err("it was built before the engine checked versions (it has no nos_game_api_version): build the \
                    game's C++ again"
            .to_string());
    };
    let version = api_version();
    if version != NOS_API_VERSION {
        return Err(format!(
            "it was built for engine API {version}, and this engine's is {NOS_API_VERSION}: build the game's C++ again"
        ));
    }
    let build = match exports.build.map(|build| build()) {
        Some(NOS_GAME_BUILD_DEBUG) => CppBuild::Debug,
        _ => CppBuild::Release,
    };
    let mut count = 0u32;
    // SAFETY: the game's NOS_GAME_CLASSES function, of this API version.
    let list = unsafe { classes(&mut count) };
    if list.is_null() {
        let said = exports.error.map(|error| text(error())).unwrap_or_default();
        return Err(if said.is_empty() {
            "it gave no classes".to_string()
        } else {
            format!("a C++ exception while making its classes: {said}")
        });
    }
    // SAFETY: `count` pointers to class tables, which live as long as the library.
    let names = unsafe { std::slice::from_raw_parts(list, count as usize) }
        .iter()
        .filter_map(|class| unsafe { class.as_ref() })
        .map(|class| text(class.name))
        .collect();
    let note = (build == CppBuild::Debug && !engine_debug).then(|| {
        "it's a debug build of the game's C++ in a release engine: it works, but runs slower, and players \
         don't have the debug runtime it needs"
            .to_string()
    });
    Ok((build, names, note, classes))
}

fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: NUL-terminated text the library keeps.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor::cpp::NosClass;

    extern "C" fn this_version() -> u32 {
        NOS_API_VERSION
    }
    extern "C" fn old_version() -> u32 {
        NOS_API_VERSION - 1
    }
    extern "C" fn debug() -> u32 {
        NOS_GAME_BUILD_DEBUG
    }
    extern "C" fn no_classes(count: *mut u32) -> *const *const NosClass {
        unsafe { *count = 0 };
        std::ptr::null()
    }
    extern "C" fn none_listed(count: *mut u32) -> *const *const NosClass {
        static LIST: [usize; 1] = [0];
        unsafe { *count = 0 };
        LIST.as_ptr() as *const *const NosClass
    }
    extern "C" fn what_threw() -> *const c_char {
        c"Lamp: no bulb".as_ptr()
    }

    fn exports(classes: CppGameEntry) -> Exports {
        Exports { api_version: Some(this_version), build: None, classes: Some(classes), error: Some(what_threw) }
    }

    fn checked(exports: &Exports, engine_debug: bool) -> Result<(CppBuild, Vec<String>, Option<String>), String> {
        check(exports, engine_debug).map(|(build, names, note, _)| (build, names, note))
    }

    #[test]
    fn the_api_version_is_checked_before_anything_else() {
        let old = Exports { api_version: Some(old_version), ..exports(no_classes) };
        let error = checked(&old, true).unwrap_err();
        let expected = format!("built for engine API {}, and this engine's is {NOS_API_VERSION}", NOS_API_VERSION - 1);
        assert!(error.contains(&expected), "{error}");
        let before = Exports { api_version: None, ..exports(no_classes) };
        assert!(checked(&before, true).unwrap_err().contains("built before the engine checked versions"));
        let not_a_game = Exports { classes: None, ..exports(no_classes) };
        assert!(checked(&not_a_game, true).unwrap_err().contains("isn't a game's library"));
    }

    #[test]
    fn an_exception_making_the_classes_is_told() {
        let error = checked(&exports(no_classes), true).unwrap_err();
        assert_eq!(error, "a C++ exception while making its classes: Lamp: no bulb");
        let silent = Exports { error: None, ..exports(no_classes) };
        assert_eq!(checked(&silent, true).unwrap_err(), "it gave no classes");
    }

    #[test]
    fn a_debug_build_works_with_a_note_in_a_release_engine() {
        let game = Exports { build: Some(debug), ..exports(none_listed) };
        let (build, names, note) = checked(&game, false).unwrap();
        assert_eq!((build, names.len()), (CppBuild::Debug, 0));
        assert!(note.unwrap().contains("debug build"));
        // In an engine with debug checks, and a release build anywhere: no note.
        assert_eq!(checked(&game, true).unwrap().2, None);
        assert_eq!(checked(&exports(none_listed), false).unwrap(), (CppBuild::Release, vec![], None));
    }

    #[test]
    fn a_missing_or_wrong_file_says_so() {
        let dir = std::env::temp_dir().join(format!("nos_cpp_game_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let missing = load_cpp_game_library(&dir.join("Nothing.dll")).unwrap_err();
        assert!(missing.message.contains("isn't there. Build the game's C++ first"), "{missing}");
        assert!(missing.to_string().starts_with("Couldn't load the game's C++ ("), "{missing}");
        let text = dir.join(format!("Text{}", std::env::consts::DLL_SUFFIX));
        std::fs::write(&text, "not a library").unwrap();
        let wrong = load_cpp_game_library(&text).unwrap_err();
        #[cfg(windows)]
        assert!(wrong.message.contains("isn't a library this computer can load"), "{wrong}");
        // Asked again, unchanged: the same answer, nothing loaded again.
        assert_eq!(load_cpp_game_library(&text).unwrap_err(), wrong);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_copy_made_lately_isnt_cleared() {
        let dir = std::env::temp_dir().join(format!("nos_cpp_game_lately_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Game-1-0.dll"), "").unwrap();
        let entry = std::fs::read_dir(&dir).unwrap().flatten().next().unwrap();
        assert!(made_lately(&entry), "another program may be about to load it");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn a_library_that_isnt_a_game_says_so() {
        // Any library of Windows' own: it has none of a game's functions.
        let system = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\version.dll");
        let error = load_cpp_game_library(&system).unwrap_err();
        assert!(error.message.contains("isn't a game's library: it has no nos_game_classes"), "{error}");
    }

    #[test]
    fn the_file_is_in_the_projects_binaries() {
        let file = cpp_game_file("Lamp");
        assert_eq!(file.parent().unwrap().file_name().unwrap(), BINARIES_DIR);
        assert_eq!(file.parent().unwrap().parent(), crate::asset_root().parent());
        #[cfg(windows)]
        assert_eq!(file.file_name().unwrap(), "Lamp.dll");
    }
}
