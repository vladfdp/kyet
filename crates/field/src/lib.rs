//! Arithmetic in binary fields of degree up to 128 over `GF(2)`.
//!
//! The binary fields provide portable, variable-time arithmetic. On Apple
//! Silicon builds with `aes` and `neon`, [`Binary64`] and [`Binary128`] use PMULL
//! for carryless multiplication and reduction. Each polynomial field shares
//! its reducer between multiplication and squaring. Portable squares spread
//! bits into even powers. [`Quadratic128`] uses two [`Binary64`] squares.
//!
//! # Choosing a representation
//!
//! - [`F2`] represents a single bit. Use `F2::from` and `bool::from` to
//!   move between field elements and Boolean values.
//! - [`Binary64`] and [`Binary128`] store polynomial coefficients in a word.
//!   Bit `i` is the coefficient of `X^i`, so the word `2` represents `X`.
//! - [`Quadratic128`] stores two [`Binary64`] coordinates. Use it when you
//!   need to multiply degree-128 elements by [`Binary64`] scalars.
//! - [`Tower2`] through [`Tower128`] each extend the preceding field by
//!   degree two, starting from [`F2`]. The low half holds the constant
//!   coordinate and the high half holds the linear coordinate.
//!
//! For batches with a shared public factor, [`TowerButterflies`] prepares
//! byte-field maps for both [`Tower8`] and [`Tower16`]. [`TowerRadix4`] applies
//! two layers with byte-subfield factors to [`Tower64`] or [`Tower128`] words.
//!
//! Import [`Field`] for identities and inversion. Addition in characteristic
//! two cancels matching terms, and multiplication reduces modulo the field's
//! defining polynomial.
//!
//! ```
//! use kyet_field::{Binary64, Field};
//!
//! let x = Binary64::from_bits(0b10).unwrap();
//! assert_eq!(x + x, Binary64::ZERO);
//! assert_eq!((x + Binary64::ONE).to_bits(), 0b11);
//! // X^64 reduces to X^4 + X^3 + X + 1.
//! assert_eq!(x.pow(64).to_bits(), 0b1_1011);
//! assert_eq!(x * x.try_inverse().unwrap(), Binary64::ONE);
//! assert_eq!(Binary64::ZERO.try_inverse(), None);
//! ```
//!
//! # Changing basis
//!
//! [`ExtensionField::embed`] maps a scalar into a larger field. A change of
//! basis preserves the field size and expresses the same element in different
//! coordinates.
//!
//! Use [`Binary64::to_tower`] and [`Tower64::to_binary`] at degree 64.
//! At degree 128, use `to_binary`, `to_quadratic` or `to_tower` to select
//! the other representation. These field isomorphisms preserve addition and
//! multiplication. Copying bits between bases can change the element.
//!
//! The tower maps use the [Plonky3 generator images](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/src/clmul/basis.rs#L39-L58).
//! In [`Tower128`], the image of the quadratic generator `Y` is
//! `0x481d71dd35879a23ea7fd2efdb1cf64c`. Both paths from [`Binary64`]
//! into [`Binary128`] give the same embedding.
//!
//! ```
//! use kyet_field::{Binary64, ExtensionField, Quadratic128, Tower128};
//!
//! let x = Binary64::from_bits(2).unwrap();
//! let q = Quadratic128::embed(x);
//! let t = Tower128::embed(x.to_tower());
//! assert_eq!(q.to_tower(), t);
//! assert_eq!(q.to_binary(), t.to_binary());
//! assert_ne!(q.to_binary().to_bits(), 2);
//! assert_eq!(t.to_binary().to_quadratic(), q);
//! ```
//!
//! All conversions are allocation-free. Ordinary scalar maps scan fixed
//! columns. Slice maps such as [`Tower64::to_binary_slice`] can use register
//! shuffles on little-endian AArch64 with NEON. The `_public` variants index
//! memory tables by input bytes and should only be used for public values.
//! No path has a constant-time guarantee. These are numeric coordinates only.

#![no_std]
#![deny(unsafe_code)]

mod arithmetic;
mod binary;
mod conversions;
mod quadratic;
mod tower;
mod traits;

pub use arithmetic::{Radix4Field, TowerButterflies, TowerRadix4, TowerTail};
pub use binary::{Binary64, Binary128, F2};
pub use quadratic::Quadratic128;
pub use tower::{Tower2, Tower4, Tower8, Tower16, Tower32, Tower64, Tower128};
pub use traits::{BinaryField, ExtensionField, Field, QuadraticExtension};
