//! The editor with no game classes: `cargo run -p editor`.
//! A game runs [`editor::run`] with its own plugin instead.

fn main() {
    editor::run(());
}
