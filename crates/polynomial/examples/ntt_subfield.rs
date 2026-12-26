//! Cantor subfield decomposition for full-width Binary64 and Binary128 data.
//!
//! Run on little-endian AArch64 with NEON. See reports/additive-ntt/subfield.md.

#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
#[path = "ntt_subfield/kernel.rs"]
mod kernel;
#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
#[path = "ntt_subfield/measure.rs"]
mod measure;

fn main() {
    #[cfg(all(
        target_arch = "aarch64",
        target_feature = "neon",
        target_endian = "little"
    ))]
    measure::run();
    #[cfg(not(all(
        target_arch = "aarch64",
        target_feature = "neon",
        target_endian = "little"
    )))]
    eprintln!("This experiment needs little-endian AArch64 with NEON.");
}
