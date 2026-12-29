//! Writes the icon of the program: `cargo run -p smooth-core --example icon`.
fn main() -> std::io::Result<()> {
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../shell/res/app.ico"), smooth_core::mark::ico())
}
