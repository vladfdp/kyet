//! Univariate and multilinear polynomial primitives over scalar fields.
//!
//! [`UnivariateCoefficientPolynomial`] stores dense monomial coefficients, and
//! [`MultilinearEvaluationPolynomial`] stores dense Boolean-hypercube evaluations.
//! Additive transforms, their domains, and specialized bases remain open pending
//! the encoding requirements of a concrete consumer.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod equality;
mod multilinear;
mod univariate;

pub use equality::{equality_hypercube, evaluate_equality};
pub use multilinear::{MultilinearEvaluationPolynomial, MultilinearPoly, PointDimensionError};
pub use univariate::{UnivariateCoefficientPolynomial, UnivariatePoly};
