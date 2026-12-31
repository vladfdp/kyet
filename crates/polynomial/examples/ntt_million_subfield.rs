//! Ordered full-field transforms with delayed reductions and coordinate splits.
//! See `reports/additive-ntt/million-subfield.md` for the protocol.

#[cfg(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon"
))]
#[allow(dead_code)]
#[path = "ntt_split/plan.rs"]
mod plan;

#[cfg(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon"
))]
#[path = "ntt_million_subfield/quadratic.rs"]
mod quadratic;

#[cfg(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon"
))]
#[path = "ntt_million_subfield/compact.rs"]
mod compact;

#[cfg(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon"
))]
#[path = "ntt_million_subfield/lazy.rs"]
mod lazy;

#[cfg(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon"
))]
#[path = "ntt_million_subfield/bench.rs"]
mod bench;

fn main() {
    #[cfg(all(
        target_arch = "aarch64",
        target_vendor = "apple",
        target_feature = "aes",
        target_feature = "neon"
    ))]
    bench::campaign();
    #[cfg(not(all(
        target_arch = "aarch64",
        target_vendor = "apple",
        target_feature = "aes",
        target_feature = "neon"
    )))]
    eprintln!("This experiment requires Apple AArch64 with AES and NEON.");
}
