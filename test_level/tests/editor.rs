//! The engine's own editor, as its exe runs it, for `editor_speed.rs`: cargo
//! gives a test only the exes of its own package. To open the Apartment, use
//! `run.cmd` (or `cargo run --bin editor -- --project test_level`).

fn main() -> std::process::ExitCode {
    editor::start()
}
