//! Compiles the Apartment's classes, which are written in C++ (`src/*.cpp`),
//! against the engine's C++ header.

use std::path::Path;

fn main() {
    let include = Path::new("../crates/ps2_engine/include");
    let mut build = cc::Build::new();
    build.cpp(true).std("c++17").include(include).include("src").warnings(true);
    for entry in std::fs::read_dir("src").unwrap().flatten() {
        let path = entry.path();
        match path.extension().and_then(|e| e.to_str()) {
            Some("cpp") => {
                build.file(&path);
            }
            Some("h") => {}
            _ => continue,
        }
        println!("cargo:rerun-if-changed={}", path.display());
    }
    println!("cargo:rerun-if-changed={}", include.display());
    build.compile("test_level_classes");

    // Classes only the tests use (tests/cpp), not the Apartment's.
    let mut tests = cc::Build::new();
    tests.cpp(true).std("c++17").include(include).warnings(true);
    for entry in std::fs::read_dir("tests/cpp").unwrap().flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("cpp") {
            tests.file(&path);
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    tests.compile("test_level_test_classes");
}
