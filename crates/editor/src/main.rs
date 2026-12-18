//! The engine's own editor: `cargo run --bin editor -- --project my_game` opens
//! the game in `my_game` (its `project.ron`, `assets/`, C++ and `Binaries/`);
//! without `--project`, no game. A game with classes in Rust runs
//! [`editor::run`] with its own plugin instead.

fn main() -> std::process::ExitCode {
    editor::start()
}
