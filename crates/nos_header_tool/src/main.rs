//! The header tool as a program, for games built with CMake (the engine's
//! `cmake/NosGame.cmake` runs it before compiling a game's classes):
//!
//!     nos_header_tool <the headers' folder> <out folder>
//!
//! writes `nos_field_comments.h` into the out folder (see the library, `lib.rs`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match nos_header_tool::run(&args) {
        Ok(_) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("nos_header_tool: {message}");
            ExitCode::FAILURE
        }
    }
}
