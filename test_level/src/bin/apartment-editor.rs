//! The editor with the Apartment's classes and assets.
//!
//!     cargo run -p test_level --bin apartment-editor

fn main() {
    editor::run(test_level::GamePlugin);
}
