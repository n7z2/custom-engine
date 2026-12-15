//! Compiles the Apartment's classes, which are written in C++ (`src/*.cpp`),
//! against the engine's C++ header, after the engine's header tool has read the
//! `///` comments above their fields (`src/*.h`) into `ps2_field_comments.h`,
//! which `Game.cpp` includes: Details shows them as the fields' tooltips.

use std::path::{Path, PathBuf};

fn main() {
    let include = Path::new("../crates/ps2_engine/include");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let headers = ps2_header_tool::headers_in("src").expect("src/ can be read");
    ps2_header_tool::write_field_comments(&headers, &out).expect("the field comments can be written");
    let mut build = cc::Build::new();
    build.cpp(true).std("c++17").include(include).include("src").include(&out).warnings(true);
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
    // A class file added (or taken away) builds again too.
    println!("cargo:rerun-if-changed=src");
    build.compile("test_level_classes");

    // Classes only the tests use (tests/cpp), not the Apartment's, with their
    // own field comments (in a folder of their own).
    let tests_out = out.join("tests");
    std::fs::create_dir_all(&tests_out).expect("OUT_DIR can be written to");
    let test_headers = ps2_header_tool::headers_in("tests/cpp").expect("tests/cpp can be read");
    ps2_header_tool::write_field_comments(&test_headers, &tests_out).expect("the field comments can be written");
    let mut tests = cc::Build::new();
    tests.cpp(true).std("c++17").include(include).include(&tests_out).warnings(true);
    for entry in std::fs::read_dir("tests/cpp").unwrap().flatten() {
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
    println!("cargo:rerun-if-changed=tests/cpp");
    tests.compile("test_level_test_classes");
}
