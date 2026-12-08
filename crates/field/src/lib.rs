//! Scalar field contracts and representations for kyet.
//!
//! The binary fields use portable, variable-time reference arithmetic.
//! Coordinate access uses each type's documented basis.

#![no_std]
#![forbid(unsafe_code)]

mod arithmetic;
mod binary;
mod conversions;
mod quadratic;
mod tower;
mod traits;

pub use binary::{Binary64, Direct128, F2};
pub use quadratic::Quadratic128;
pub use tower::{Tower2, Tower4, Tower8, Tower16, Tower32, Tower64, Tower128};
pub use traits::{BinaryField, ExtensionField, Field, QuadraticExtension};
