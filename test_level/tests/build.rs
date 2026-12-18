//! Builds what the Apartment's tests need. First the Apartment's own classes
//! (`../src/*.cpp`) into `../Binaries/Apartment.dll` with its `CMakeLists.txt`, so
//! the tests run on the code as it is: the game itself doesn't need this, it's
//! built by the editor's Build C++, `run.cmd` or CMake. The engine's header tool
//! reads the `///` comments above their fields into `nos_field_comments.h` first,
//! which `Game.cpp` includes, as tooltips: here its library, as its exe may not
//! be built yet.
//!
//! Then what only the tests use: classes compiled into them (`cpp/`), and game
//! libraries built in several ways (`dll/`).

use std::{
    path::{Path, PathBuf},
    process::Command,
};

fn main() {
    let include = Path::new("../../crates/nos_engine/include");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    build_game(&out);
    println!("cargo:rerun-if-changed={}", include.display());
    build_test_classes(include, &out);
    build_test_libraries(include, &out);
}

/// The Apartment's library, with CMake.
fn build_game(out: &Path) {
    let comments = out.join("comments");
    std::fs::create_dir_all(&comments).expect("OUT_DIR can be written to");
    let headers = nos_header_tool::headers_in("../src").expect("src/ can be read");
    nos_header_tool::write_field_comments(&headers, &comments).expect("the field comments can be written");
    // An optimised build with what a debugger needs, as `cc` built the classes
    // before; Release for `cargo build --release`.
    let config = if std::env::var("PROFILE").as_deref() == Ok("release") { "Release" } else { "RelWithDebInfo" };
    let source = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let source = source.parent().expect("tests/ is in the game's folder");
    let build = nos_build_tool::GameBuild::new(source, out.join("cmake"), config)
        .set("NOS_FIELD_COMMENTS_DIR", nos_build_tool::cmake_path(&comments));
    match nos_build_tool::build_game(&build) {
        Ok(said) => {
            for line in said.lines().filter(|line| line.contains("warning")) {
                println!("cargo:warning={}", line.trim());
            }
        }
        Err(error) => panic!("{error}"),
    }
    for entry in std::fs::read_dir("../src").unwrap().flatten() {
        let path = entry.path();
        if matches!(path.extension().and_then(|e| e.to_str()), Some("cpp" | "h")) {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    // A class file added (or taken away) builds again too; so does the library
    // changed or gone (built again from Visual Studio, or deleted). This runs
    // once more after every build that wrote the library (cargo sees it newer
    // than this run's start): CMake then finds nothing to do and leaves it as it
    // is, so it's a few seconds, once. Cheaper than missing a deleted library.
    println!("cargo:rerun-if-changed=../src");
    println!("cargo:rerun-if-changed=../CMakeLists.txt");
    println!("cargo:rerun-if-changed=../../crates/nos_engine/cmake");
    println!("cargo:rerun-if-changed=../Binaries/Apartment.dll");
    println!("cargo:rerun-if-env-changed={}", nos_build_tool::CMAKE_VARIABLE);
}

/// Classes only the tests use (cpp/), not the Apartment's, with their own
/// field comments (in a folder of their own), compiled into the tests.
fn build_test_classes(include: &Path, out: &Path) {
    let tests_out = out.join("tests");
    std::fs::create_dir_all(&tests_out).expect("OUT_DIR can be written to");
    let test_headers = nos_header_tool::headers_in("cpp").expect("cpp/ can be read");
    nos_header_tool::write_field_comments(&test_headers, &tests_out).expect("the field comments can be written");
    let mut tests = cc::Build::new();
    tests.cpp(true).std("c++17").include(include).include(&tests_out).warnings(true);
    for entry in std::fs::read_dir("cpp").unwrap().flatten() {
        let path = entry.path();
        match path.extension().and_then(|e| e.to_str()) {
            Some("cpp") => {
                tests.file(&path);
            }
            Some("h") => {}
            _ => continue,
        }
        println!("cargo:rerun-if-changed={}", path.display());
    }
    println!("cargo:rerun-if-changed=cpp");
    tests.compile("apartment_test_classes");
}

/// Game libraries for the tests of loading one (game_library.rs), each
/// from dll/GameProbe.cpp, built by the compiler itself into OUT_DIR/dll:
/// as it is, changed (GameProbeB, for Hot Reload; GameProbeBThrows, its Probe's
/// constructor throwing), as a debug build, for an
/// older API, with a class that throws, and needing a DLL of its own
/// (GameProbeHelper.cpp): beside it (GameProbeNeeds), or built in a folder of
/// its own and then deleted (GameProbeOrphan).
fn build_test_libraries(include: &Path, out: &Path) {
    let dir = out.join("dll");
    std::fs::create_dir_all(&dir).expect("OUT_DIR can be written to");
    let (source, helper) = (Path::new("dll/GameProbe.cpp"), Path::new("dll/GameProbeHelper.cpp"));
    println!("cargo:rerun-if-changed={}", source.display());
    println!("cargo:rerun-if-changed={}", helper.display());
    println!("cargo:rustc-env=NOS_TEST_LIBRARIES={}", dir.display());
    let compiler = cc::Build::new().cpp(true).get_compiler();
    // Visual C++ only: the tests are for Windows (rule 12).
    if !compiler.is_like_msvc() {
        return;
    }
    let gone = dir.join("gone");
    let compile = |name: &str, into: &Path, source: &Path, flags: &[&str], link: &[PathBuf]| {
        let objects = into.join(format!("{name}-obj"));
        std::fs::create_dir_all(&objects).expect("OUT_DIR can be written to");
        let mut command = Command::new(compiler.path());
        for (key, value) in compiler.get_envs() {
            command.env(key, value);
        }
        command
            .args(["/nologo", "/EHsc", "/std:c++17", "/LD"])
            .args(flags)
            .arg("/I")
            .arg(include)
            .arg(source)
            .arg(format!("/Fe{}", into.join(format!("{name}.dll")).display()))
            .arg(format!("/Fo{}\\", objects.display()))
            .args(link);
        let output = command.output().expect("the C++ compiler runs");
        assert!(output.status.success(), "{name}: {}", String::from_utf8_lossy(&output.stdout));
    };
    let ways: [(&str, &[&str]); 6] = [
        ("GameProbe", &["/MD"]),
        ("GameProbeB", &["/MD", "/DNOS_PROBE_B"]),
        ("GameProbeBThrows", &["/MD", "/DNOS_PROBE_B", "/DNOS_PROBE_CTOR_THROWS"]),
        ("GameProbeDebug", &["/MDd", "/D_DEBUG"]),
        ("GameProbeOld", &["/MD", "/DNOS_PROBE_OLD_API"]),
        ("GameProbeThrows", &["/MD", "/DNOS_PROBE_THROWS"]),
    ];
    for (name, flags) in ways {
        compile(name, &dir, source, flags, &[]);
    }
    compile("GameProbeHelper", &dir, helper, &["/MD"], &[]);
    compile("GameProbeNeeds", &dir, source, &["/MD", "/DNOS_PROBE_NEEDS_HELPER"], &[dir.join("GameProbeHelper.lib")]);
    std::fs::create_dir_all(&gone).expect("OUT_DIR can be written to");
    compile("GameProbeGone", &gone, helper, &["/MD"], &[]);
    let needs_gone = [gone.join("GameProbeGone.lib")];
    compile("GameProbeOrphan", &dir, source, &["/MD", "/DNOS_PROBE_NEEDS_HELPER"], &needs_gone);
    std::fs::remove_file(gone.join("GameProbeGone.dll")).expect("the helper it needs can be deleted");
}
