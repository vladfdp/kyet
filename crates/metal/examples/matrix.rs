//! Matched CPU and GPU samples. See benches/metal-guide.md for scope and limits.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[allow(dead_code)]
#[path = "../../../benches/common/mod.rs"]
mod common;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "matrix/mod.rs"]
mod matrix;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn main() {
    matrix::run()
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn main() {
    eprintln!("This example requires Apple Silicon macOS.");
}
