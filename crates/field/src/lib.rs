//! Scalar field contracts and representations for kyet.
//!
//! The binary fields provide portable, variable-time arithmetic. On Apple
//! Silicon builds with `aes` and `neon`, `Binary64` and `Direct128` use PMULL
//! for carryless multiplication.
//!
//! # Changing basis
//!
//! Use [`Binary64::to_tower`] and [`Tower64::to_binary`] at degree 64.
//! At degree 128, use `to_direct`, `to_quadratic` or `to_tower` to select
//! the other representation. These are field isomorphisms. Copying the
//! coordinate bits between different bases would change the element.
//!
//! The tower maps use the [Plonky3 generator images](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/src/clmul/basis.rs#L39-L58).
//! In [`Tower128`], the image of the quadratic generator `Y` is
//! `0x481d71dd35879a23ea7fd2efdb1cf64c`. Both paths from [`Binary64`]
//! into [`Direct128`] give the same embedding.
//!
//! ```
//! use kyet_field::{Binary64, ExtensionField, Quadratic128, Tower128};
//!
//! let x = Binary64::from_bits(2).unwrap();
//! let q = Quadratic128::embed(x);
//! let t = Tower128::embed(x.to_tower());
//! assert_eq!(q.to_tower(), t);
//! assert_eq!(q.to_direct(), t.to_direct());
//! assert_eq!(t.to_direct().to_quadratic(), q);
//! ```
//!
//! All conversions are allocation-free. The ordinary methods use fixed
//! column scans. The `_public` variants index tables by input bytes and
//! should only be used for public values. Neither path has a constant-time
//! guarantee. These conventions define numeric coordinates only.

#![no_std]
#![deny(unsafe_code)]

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
