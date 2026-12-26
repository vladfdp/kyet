//! Synchronous Metal compute on Apple Silicon Macs.
//!
//! The native API requires macOS and an Apple7 or newer GPU. CPU arithmetic
//! remains available independently through `kyet-field` and `kyet-polynomial`.

/// Failures are explicit. No operation silently falls back to CPU arithmetic.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// No supported device or queue was available.
    Device,
    /// Invalid batch, point, or launch dimensions.
    Shape,
    /// The batch belongs to another context.
    Context,
    /// A size overflowed or exceeded a device limit.
    Limit,
    /// A device buffer or host result allocation failed.
    Allocation,
    /// The runtime compiler or pipeline builder rejected a shader.
    Compile(String),
    /// A command could not be encoded or completed.
    Execution(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Metal error: {self:?}")
    }
}
impl std::error::Error for Error {}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod dispatch;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use dispatch::MetalContext;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod batch;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod fold;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use batch::{Coordinate, MetalBatch};
#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
mod probes;
pub mod window;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use fold::{Kernel, Prepared};
pub mod schedule;
pub use schedule::Layout;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod evaluate;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use evaluate::Evaluation;
mod conversions;
mod equality;
pub use conversions::Direction;
pub use equality::one_product;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod maps;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod micro;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use micro::ProductKernel;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod factor;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use factor::Factor;
mod product_round;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod tiles;
pub use product_round::product_messages;
pub mod additive;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod bitdot;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod dot;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod packed;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod resident;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use packed::evaluate_packed_cpu;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use resident::PackedTables;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod scales;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod scan;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod sliced;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use dot::DotKernel;
