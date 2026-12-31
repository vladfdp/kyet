//! Compare Apple Silicon carryless reduction schedules on a complete forward additive NTT.
//!
//! See `reports/additive-ntt/hardware.md` for the experiment and data format.

#[cfg(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon",
))]
#[path = "ntt_pmull/matrix.rs"]
mod matrix;

fn main() {
    #[cfg(all(
        target_arch = "aarch64",
        target_vendor = "apple",
        target_feature = "aes",
        target_feature = "neon",
    ))]
    matrix::run();
    #[cfg(not(all(
        target_arch = "aarch64",
        target_vendor = "apple",
        target_feature = "aes",
        target_feature = "neon",
    )))]
    eprintln!("This experiment needs Apple AArch64 with AES and NEON.");
}
