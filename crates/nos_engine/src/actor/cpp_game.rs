//! A C++ game built as a library of its own, `Binaries/Name.dll` beside its
//! `project.ron` (`libName.so` on Linux), with the engine's `cmake/NosGame.cmake`:
//! the editor and the game's exe load it, as Unreal loads a project's game module.
//! Guide: `docs/manual/Cpp.md`.
//!
//! What the library gives the engine (`engine.h`; `NOS_GAME_CLASSES` makes it):
//! the API version it was built with, checked before anything else of it is
//! called; how it was built; its classes and kinds of data; and what went wrong making them. Every
//! way it can fail is said in words, never a crash. The version is the only
//! guard: it goes up with any change to what `engine.h` shares (its structs, its
//! enum numbers, `NosClass`, `NosApi`), not only the function table.
//!
//! A copy of the file is loaded, from the system's temp folder, so the game's C++
//! can be built again while the editor runs (Windows locks a library that's
//! loaded), and loaded again (`hot_reload`). A loaded library stays loaded as
//! long as anything of it is left: its classes in the registry, an object of
//! one of them. When the last goes, it's unloaded and its copy deleted.
//!
//! The DLLs a game ships beside its library in `Binaries/` (FMOD, Steam) aren't
//! copied: Windows loads them from there and keeps them locked while the
//! library is loaded. They're other people's and don't change while the editor
//! runs; one a game builds itself and changes while the editor runs can't be
//! written over until the editor is closed (or the game's library is unloaded).

use std::{
    ffi::{c_char, CStr},
    fmt, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc, Mutex, Weak,
    },
    time::{Duration, SystemTime},
};

use bevy::prelude::*;

use super::cpp::{CppAppExt, CppGameEntry, NOS_API_VERSION};
use crate::project::project_dir;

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
#[derive(Clone)]
pub struct CppGameLibrary {
    /// The file it was loaded from (a copy of it was loaded).
    pub file: PathBuf,
    pub build: CppBuild,
    /// Its classes' names, as the editor shows them.
    pub classes: Vec<String>,
    /// Its kinds of data's ([`GameData`](super::GameData)).
    pub data_kinds: Vec<String>,
    /// Something to know though it works: a debug build in a release engine.
    pub note: Option<String>,
    /// The library itself, kept loaded by this; none in what's only told
    /// ([`CppGameLibraries`]), so that doesn't keep it.
    pub(crate) code: Option<GameCode>,
}

impl fmt::Debug for CppGameLibrary {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_struct("CppGameLibrary")
            .field("file", &self.file)
            .field("build", &self.build)
            .field("classes", &self.classes)
            .field("data_kinds", &self.data_kinds)
            .field("note", &self.note)
            .field("loaded", &self.code.is_some())
            .finish()
    }
}

impl CppGameLibrary {
    /// The same, without keeping the library loaded: what's kept to be told.
    pub(crate) fn told(&self) -> Self {
        Self { code: None, ..self.clone() }
    }
}

/// A loaded library's classes, and what keeps it loaded.
#[derive(Clone)]
pub(crate) struct GameCode {
    pub(crate) library: Arc<OpenLibrary>,
    pub(crate) entry: CppGameEntry,
}

/// A copy of a game's library, loaded. Dropped with the last thing of it (its
/// classes' tables, its objects): then unloaded, its folder no longer searched
/// for DLLs, and the copy deleted.
pub(crate) struct OpenLibrary {
    library: Option<libloading::Library>,
    copy: PathBuf,
    /// Windows' `AddDllDirectory` cookie for `Binaries/`, removed with it.
    search: Option<usize>,
}

impl Drop for OpenLibrary {
    fn drop(&mut self) {
        // Unloads it: its global objects' destructors run.
        drop(self.library.take());
        if let Some(cookie) = self.search.take() {
            stop_searching(cookie);
        }
        let _ = std::fs::remove_file(&self.copy);
    }
}

/// A C++ game's library that couldn't be loaded, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CppGameError {
    pub file: PathBuf,
    /// What kind of failure: building the game's C++ again mends some.
    pub failure: CppGameFailure,
    pub message: String,
}

/// Why a C++ game's library couldn't be loaded, as far as building it again
/// goes (Unreal: `EModuleLoadResult`, and the editor's "missing or built with
/// a different engine version" check as it starts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CppGameFailure {
    /// There's no file: not built yet, or a failed link deleted it.
    Missing,
    /// Built for another API version of the engine, or before versions were
    /// checked.
    OtherVersion,
    /// Anything else: not a library for this computer, a DLL it needs
    /// missing, not a game's, an exception as it started or made its classes.
    Other,
}

impl CppGameFailure {
    /// Whether building the game's C++ again would mend it.
    pub fn needs_building(self) -> bool {
        matches!(self, Self::Missing | Self::OtherVersion)
    }
}

impl fmt::Display for CppGameError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Couldn't load the game's C++ ({}): {}", self.file.display(), self.message)
    }
}

impl std::error::Error for CppGameError {}

/// Each C++ game library the app loaded
/// ([`CppAppExt::load_cpp_game`](super::cpp::CppAppExt::load_cpp_game)) and how
/// it is now, in that order, for the editor to show: the library in use, or
/// why there's none. A Hot Reload changes it: the new library, or, if that
/// failed, the one still in use (and the failure if none is).
#[derive(Resource, Default, Debug)]
pub struct CppGameLibraries(pub Vec<Result<CppGameLibrary, CppGameError>>);

impl CppGameLibraries {
    /// How the library `file` is now, if the app loaded it.
    pub fn get(&self, file: &Path) -> Option<&Result<CppGameLibrary, CppGameError>> {
        self.0.iter().find(|loaded| file_of(loaded) == file)
    }

    /// Puts how `file` is now in its place (or last, if it's new to the list).
    pub(crate) fn set(&mut self, now: Result<CppGameLibrary, CppGameError>) {
        let file = file_of(&now).to_path_buf();
        match self.0.iter_mut().find(|loaded| file_of(loaded) == file) {
            Some(place) => *place = now,
            None => self.0.push(now),
        }
    }
}

fn file_of(loaded: &Result<CppGameLibrary, CppGameError>) -> &Path {
    match loaded {
        Ok(game) => &game.file,
        Err(error) => &error.file,
    }
}

/// Where the running project's C++ library called `name` is built: in
/// `Binaries/` beside its `project.ron`, `Name.dll` on Windows (`libName.so` on
/// Linux), as `nos_add_game(Name ...)` in its `CMakeLists.txt` makes it. Unreal:
/// `FModuleManager::GetModuleFilename`.
pub fn cpp_game_file(name: &str) -> PathBuf {
    library_in(&project_dir(), name)
}

fn library_in(project: &Path, name: &str) -> PathBuf {
    let file = format!("{}{name}{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX);
    project.join(BINARIES_DIR).join(file)
}

/// The C++ game libraries of the project in `project`: the one its
/// `CMakeLists.txt` names (`nos_add_game(Name src)`), whether it's built yet or
/// not; without one (a finished game ships none), every game's library in its
/// `Binaries/`, the other DLLs there (FMOD, Steam) left out. None if it has no
/// C++. Unreal: the modules a `.uproject` lists.
pub fn project_cpp_files(project: &Path) -> Vec<PathBuf> {
    if let Ok(sources) = nos_build_tool::GameSources::find(project) {
        return vec![library_in(project, &sources.name)];
    }
    let Ok(entries) = std::fs::read_dir(project.join(BINARIES_DIR)) else { return Vec::new() };
    let is_library = |file: &PathBuf| {
        file.extension().is_some_and(|e| e.eq_ignore_ascii_case(std::env::consts::DLL_EXTENSION)) && exports_classes(file)
    };
    let mut files: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).filter(is_library).collect();
    files.sort();
    files
}

/// Whether the library `file` names `nos_game_classes`, what every game's
/// exports: read from the file, as loading it would run it.
fn exports_classes(file: &Path) -> bool {
    let export = b"nos_game_classes\0";
    std::fs::read(file).is_ok_and(|bytes| bytes.windows(export.len()).any(|at| at == export))
}

/// Loads the running project's C++ ([`project_cpp_files`], of [`project_dir`]),
/// for an exe that opens any project: the engine's own editor and game. A
/// project without C++ adds nothing. Unreal: the engine loading a project's
/// modules as it starts.
pub struct ProjectCppPlugin;

impl Plugin for ProjectCppPlugin {
    fn build(&self, app: &mut App) {
        for file in project_cpp_files(&project_dir()) {
            app.load_cpp_game(file);
        }
    }
}

/// A file's time of change and length: it changed if these did.
pub(crate) type Stamp = (Option<SystemTime>, u64);

/// One file loaded (or tried) in this program, as it was then.
struct Tried {
    file: PathBuf,
    stamp: Stamp,
    /// What it gave, told, with the library while anything keeps it loaded.
    result: Result<(CppGameLibrary, Weak<OpenLibrary>, CppGameEntry), (CppGameFailure, String)>,
}

/// Every library loaded so far: the same file, unchanged, isn't loaded twice
/// while the first is still loaded.
static TRIED: Mutex<Vec<Tried>> = Mutex::new(Vec::new());

/// A file's [`Stamp`], or what's wrong with it, in words.
pub(crate) fn stamp_of(file: &Path) -> Result<Stamp, String> {
    let metadata = std::fs::metadata(file).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => "it isn't there. Build the game's C++ first, with its CMakeLists.txt".to_string(),
        _ => format!("it can't be read: {e}"),
    })?;
    Ok((metadata.modified().ok(), metadata.len()))
}

/// A file that can't be read: [`CppGameFailure::Missing`] if it isn't there.
pub(crate) fn missing_or_other(file: &Path) -> CppGameFailure {
    match std::fs::metadata(file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => CppGameFailure::Missing,
        _ => CppGameFailure::Other,
    }
}

/// Seconds a library file must be left alone, after it was last written,
/// before it's loaded again: a compiler may still be writing it.
pub const CPP_GAME_SETTLE: Duration = Duration::from_secs(1);

/// Whether `file` is there, whole: nothing wrote it in the last
/// [`CPP_GAME_SETTLE`], and nothing has it open to write (a linker writing
/// it). Unreal waits for its build to end; a library built from Visual Studio
/// is seen this way.
pub(crate) fn is_settled(file: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(file) else { return false };
    metadata.modified().is_ok_and(old_enough) && nobody_writes(file)
}

/// Whether a file written at `written` was left alone for [`CPP_GAME_SETTLE`].
/// A time still to come (another computer's clock, a network drive) counts as
/// long ago: it would never settle, and whether it's open to write still says
/// if it's being written.
fn old_enough(written: SystemTime) -> bool {
    written.elapsed().map_or(true, |age| age >= CPP_GAME_SETTLE)
}

/// Whether `file` can be opened with nobody else allowed to write it: not if
/// something has it open to write.
pub(crate) fn nobody_writes(file: &Path) -> bool {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ and FILE_SHARE_DELETE, not FILE_SHARE_WRITE: a
        // linker that renames its finished file over this one isn't stopped.
        options.share_mode(1 | 4);
    }
    options.open(file).is_ok()
}

/// Loads the C++ game library `file` (a copy of it) and checks it: its API
/// version first, then how it was built and its classes. The same file loaded
/// again, unchanged, gives the same library (or the same error) while that one
/// is still loaded. Unreal: `FModuleManager::LoadModuleWithFailureReason`.
pub fn load_cpp_game_library(file: &Path) -> Result<CppGameLibrary, CppGameError> {
    load(file, false)
}

/// Loads `file` as [`load_cpp_game_library`] does, `again`: a new copy even if
/// it's loaded already and unchanged, for a Hot Reload by hand.
pub(crate) fn load(file: &Path, again: bool) -> Result<CppGameLibrary, CppGameError> {
    let fail = |(failure, message): (CppGameFailure, String)| CppGameError { file: file.to_path_buf(), failure, message };
    let other = |message: String| (CppGameFailure::Other, message);
    let stamp = stamp_of(file).map_err(|message| fail((missing_or_other(file), message)))?;
    let mut tried = TRIED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(earlier) = tried.iter().find(|t| t.file == file && t.stamp == stamp) {
        match &earlier.result {
            Err(why) if !again => return Err(fail(why.clone())),
            Ok((told, library, entry)) if !again => {
                if let Some(library) = library.upgrade() {
                    return Ok(CppGameLibrary { code: Some(GameCode { library, entry: *entry }), ..told.clone() });
                }
            }
            _ => {}
        }
    }
    tried.retain(|t| !(t.file == file && t.stamp == stamp));
    let copy = copy_to_load(file).map_err(|e| fail(other(format!("it couldn't be copied to be loaded: {e}"))))?;
    let result = open(&copy, file.parent().unwrap_or(Path::new("."))).map_err(other).and_then(|library| {
        // SAFETY: these are the functions engine.h gives these names to, with
        // these signatures; they're used only while `library` is loaded.
        let exports = unsafe {
            Exports {
                api_version: export(library.get(), b"nos_game_api_version\0"),
                build: export(library.get(), b"nos_game_build\0"),
                classes: export(library.get(), b"nos_game_classes\0"),
                error: export(library.get(), b"nos_game_error\0"),
            }
        };
        // A library that fails its checks is unloaded here, with `library`.
        let Checked { build, classes, data_kinds, note, entry } = check(&exports, cfg!(debug_assertions))?;
        Ok(CppGameLibrary { file: file.to_path_buf(), build, classes, data_kinds, note, code: Some(GameCode { library, entry }) })
    });
    let kept = match &result {
        Ok(game) => {
            let code = game.code.as_ref().expect("just loaded");
            Ok((game.told(), Arc::downgrade(&code.library), code.entry))
        }
        Err(message) => Err(message.clone()),
    };
    tried.push(Tried { file: file.to_path_buf(), stamp, result: kept });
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
pub(crate) fn made_lately(entry: &std::fs::DirEntry) -> bool {
    const LATELY: std::time::Duration = std::time::Duration::from_secs(10);
    let Ok(metadata) = entry.metadata() else { return true };
    let made = metadata.created().or_else(|_| metadata.modified());
    made.ok().and_then(|made| made.elapsed().ok()).is_none_or(|age| age < LATELY)
}

impl OpenLibrary {
    fn get(&self) -> &libloading::Library {
        self.library.as_ref().expect("loaded until dropped")
    }
}

/// Loads the library at `copy`, until the last [`Arc`] of it goes (then the
/// copy is deleted too; also if it can't be loaded). The libraries it needs
/// are looked for in `beside` (the original's folder, `Binaries/`: a game ships
/// its own there), then where Windows' own safe search looks: the exe's folder
/// and System32 (not the PATH).
fn open(copy: &Path, beside: &Path) -> Result<Arc<OpenLibrary>, String> {
    let mut open = OpenLibrary { library: None, copy: copy.to_path_buf(), search: None };
    // SAFETY: loading runs the library's start-up code (its global objects'
    // constructors), which is the game's own.
    #[cfg(windows)]
    let library = {
        use libloading::os::windows::{Library, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS};
        open.search = search_in(beside);
        unsafe { Library::load_with_flags(copy, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS) }.map(libloading::Library::from)
    };
    #[cfg(not(windows))]
    let library = {
        let _ = beside;
        unsafe { libloading::Library::new(copy) }
    };
    // On a failure, `open` is dropped here: the folder isn't searched, the copy goes.
    open.library = Some(library.map_err(|error| load_error(&error))?);
    Ok(Arc::new(open))
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn AddDllDirectory(new_directory: *const u16) -> *mut std::ffi::c_void;
    fn RemoveDllDirectory(cookie: *mut std::ffi::c_void) -> i32;
}

/// Adds `folder` to where libraries loaded with
/// `LOAD_LIBRARY_SEARCH_DEFAULT_DIRS` look for the libraries they need
/// (Windows' `AddDllDirectory`), until [`stop_searching`] with what it gives.
#[cfg(windows)]
fn search_in(folder: &Path) -> Option<usize> {
    use std::os::windows::ffi::OsStrExt;
    let folder = std::path::absolute(folder).ok()?;
    let wide: Vec<u16> = folder.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: a NUL-terminated absolute path; a null result (no such folder)
    // only means nothing more is searched.
    let cookie = unsafe { AddDllDirectory(wide.as_ptr()) };
    (!cookie.is_null()).then_some(cookie as usize)
}

/// Takes a folder [`search_in`] added out of the search again.
fn stop_searching(cookie: usize) {
    // SAFETY: a cookie AddDllDirectory gave, removed once.
    #[cfg(windows)]
    unsafe {
        RemoveDllDirectory(cookie as *mut std::ffi::c_void)
    };
    #[cfg(not(windows))]
    let _ = cookie;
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
/// `T` must be the signature `engine.h` gives that name, and it's only used
/// while `library` is loaded.
unsafe fn export<T: Copy>(library: &libloading::Library, name: &[u8]) -> Option<T> {
    unsafe { library.get::<T>(name) }.ok().map(|symbol| *symbol)
}

/// What a game's library gives, each if it's there.
struct Exports {
    api_version: Option<extern "C" fn() -> u32>,
    build: Option<extern "C" fn() -> u32>,
    classes: Option<CppGameEntry>,
    error: Option<extern "C" fn() -> *const c_char>,
}

/// What a library that can be used says about itself.
#[derive(Debug)]
struct Checked {
    build: CppBuild,
    classes: Vec<String>,
    data_kinds: Vec<String>,
    note: Option<String>,
    entry: CppGameEntry,
}

/// Checks a library's exports, in the engine (`engine_debug`: a build with debug
/// checks): how it was built, its classes' names, a note, and its classes' entry.
/// Nothing but the version is called before the version matches: a library of
/// another version may lay out `NosClass`, its values or its numbers otherwise.
fn check(exports: &Exports, engine_debug: bool) -> Result<Checked, (CppGameFailure, String)> {
    let Some(classes) = exports.classes else {
        let why = "it isn't a game's library: it has no nos_game_classes (NOS_GAME_CLASSES, in one of the \
                   game's .cpp files, makes it)";
        return Err((CppGameFailure::Other, why.to_string()));
    };
    let Some(api_version) = exports.api_version else {
        let why = "it was built before the engine checked versions (it has no nos_game_api_version): build the \
                   game's C++ again";
        return Err((CppGameFailure::OtherVersion, why.to_string()));
    };
    let version = api_version();
    if version != NOS_API_VERSION {
        return Err((
            CppGameFailure::OtherVersion,
            format!("it was built for engine API {version}, and this engine's is {NOS_API_VERSION}: build the game's C++ again"),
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
        return Err((
            CppGameFailure::Other,
            if said.is_empty() { "it gave no classes".to_string() } else { format!("a C++ exception while making its classes: {said}") },
        ));
    }
    // SAFETY: `count` pointers to class tables, which live as long as the library.
    let tables: Vec<_> =
        unsafe { std::slice::from_raw_parts(list, count as usize) }.iter().filter_map(|class| unsafe { class.as_ref() }).collect();
    let names = |data: bool| tables.iter().filter(|table| table.data == data).map(|table| text(table.name)).collect();
    let note = (build == CppBuild::Debug && !engine_debug).then(|| {
        "it's a debug build of the game's C++ in a release engine: it works, but runs slower, and players \
         don't have the debug runtime it needs"
            .to_string()
    });
    Ok(Checked { build, classes: names(false), data_kinds: names(true), note, entry: classes })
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
        check(exports, engine_debug).map(|game| (game.build, game.classes, game.note)).map_err(|(_, why)| why)
    }

    fn failure(exports: &Exports) -> CppGameFailure {
        check(exports, true).err().map(|(failure, _)| failure).expect("refused")
    }

    #[test]
    fn a_projects_libraries_are_the_one_cmake_names_or_the_games_in_binaries() {
        let dir = std::env::temp_dir().join(format!("nos_project_cpp_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(BINARIES_DIR)).unwrap();
        assert!(project_cpp_files(&dir).is_empty(), "no C++");
        assert!(project_cpp_files(&dir.join("nowhere")).is_empty());
        // A finished game: its library, not the DLL it ships beside it.
        let (lamp, fmod) = (library_in(&dir, "Lamp"), library_in(&dir, "fmod"));
        std::fs::write(&lamp, b"MZ..\0nos_game_api_version\0nos_game_classes\0..").unwrap();
        std::fs::write(&fmod, b"MZ..\0FMOD_System_Create\0..").unwrap();
        std::fs::write(dir.join(BINARIES_DIR).join("Lamp.pdb"), b"nos_game_classes\0").unwrap();
        assert_eq!(project_cpp_files(&dir), [lamp]);
        // With its CMakeLists.txt: what that builds, built or not, and nothing
        // left in Binaries/ from an older name.
        std::fs::write(dir.join("CMakeLists.txt"), "# a game\nnos_add_game(Hall src)\n").unwrap();
        assert_eq!(project_cpp_files(&dir), [library_in(&dir, "Hall")]);
        let _ = std::fs::remove_dir_all(&dir);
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
        // Building again mends another version, not a library that isn't a game's.
        assert_eq!((failure(&old), failure(&before)), (CppGameFailure::OtherVersion, CppGameFailure::OtherVersion));
        assert_eq!((failure(&not_a_game), failure(&exports(no_classes))), (CppGameFailure::Other, CppGameFailure::Other));
        assert!(CppGameFailure::Missing.needs_building() && !CppGameFailure::Other.needs_building());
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
        assert_eq!(missing.failure, CppGameFailure::Missing);
        let text = dir.join(format!("Text{}", std::env::consts::DLL_SUFFIX));
        std::fs::write(&text, "not a library").unwrap();
        let wrong = load_cpp_game_library(&text).unwrap_err();
        #[cfg(windows)]
        assert!(wrong.message.contains("isn't a library this computer can load"), "{wrong}");
        assert_eq!(wrong.failure, CppGameFailure::Other);
        // Asked again, unchanged: the same answer, nothing loaded again.
        assert_eq!(load_cpp_game_library(&text).unwrap_err(), wrong);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_dated_in_the_future_counts_as_settled() {
        let now = SystemTime::now();
        assert!(!old_enough(now), "just written");
        assert!(old_enough(now - CPP_GAME_SETTLE - Duration::from_millis(10)));
        assert!(old_enough(now + Duration::from_secs(3600)), "another clock: else it never settles");
    }

    #[cfg(windows)]
    #[test]
    fn a_file_open_to_write_isnt_settled_but_one_open_to_rename_is() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("nos_cpp_game_settle_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Game.dll");
        std::fs::write(&file, "built").unwrap();
        assert!(nobody_writes(&file));
        {
            // A linker writing it.
            let _writing = std::fs::OpenOptions::new().write(true).share_mode(1 | 2 | 4).open(&file).unwrap();
            assert!(!nobody_writes(&file));
        }
        {
            // A linker about to rename its finished file over it: reading
            // and deleting (GENERIC_READ, DELETE), not writing.
            let _renaming =
                std::fs::OpenOptions::new().access_mode(0x8000_0000 | 0x0001_0000).share_mode(1 | 4).open(&file).unwrap();
            assert!(nobody_writes(&file));
        }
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
    fn the_libraries_list_says_how_each_is_now() {
        let error = |file: &str, failure| CppGameError { file: file.into(), failure, message: "why".into() };
        let mut list = CppGameLibraries::default();
        list.set(Err(error("A.dll", CppGameFailure::Missing)));
        list.set(Err(error("B.dll", CppGameFailure::Other)));
        list.set(Err(error("A.dll", CppGameFailure::OtherVersion)));
        assert_eq!(list.0.len(), 2, "in its place");
        assert_eq!(list.get(Path::new("A.dll")).and_then(|l| l.as_ref().err()).map(|e| e.failure), Some(CppGameFailure::OtherVersion));
        assert!(list.get(Path::new("C.dll")).is_none());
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
