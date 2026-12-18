//! The build tool as a program, for scripts and the command line:
//!
//!     nos_build_tool <the game's folder>
//!
//! builds the game's C++ with CMake into its `Binaries/`, as the editor's
//! Build C++ does (see the library, `lib.rs`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match nos_build_tool::run(&args, |line| println!("{line}")) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("nos_build_tool: {message}");
            ExitCode::FAILURE
        }
    }
}
