//! Compare alternative GPU schedules and representations with matched CPU work.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[allow(dead_code)]
#[path = "../../../benches/common/mod.rs"]
mod common;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "alternatives/mod.rs"]
mod alternatives;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn main() {
    alternatives::run()
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn main() {
    eprintln!("This example requires Apple Silicon macOS.")
}
