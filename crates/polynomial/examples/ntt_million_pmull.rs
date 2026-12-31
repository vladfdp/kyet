//! Direct additive PMULL experiments on Apple Silicon.

#[cfg(all(
    target_arch = "aarch64",
    target_endian = "little",
    target_feature = "aes",
    target_feature = "neon"
))]
#[path = "ntt_million_pmull/bench.rs"]
mod bench;
#[cfg(all(
    target_arch = "aarch64",
    target_endian = "little",
    target_feature = "aes",
    target_feature = "neon"
))]
#[path = "ntt_million_pmull/kernel.rs"]
mod kernel;

fn main() {
    #[cfg(all(
        target_arch = "aarch64",
        target_endian = "little",
        target_feature = "aes",
        target_feature = "neon"
    ))]
    bench::run();
    #[cfg(not(all(
        target_arch = "aarch64",
        target_endian = "little",
        target_feature = "aes",
        target_feature = "neon"
    )))]
    eprintln!("This example requires little-endian AArch64 with AES and NEON.");
}
