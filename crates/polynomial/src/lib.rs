//! Dense univariate and multilinear polynomials over fields implementing `kyet_field::Field`.
//!
//! Each polynomial owns its coefficient or evaluation vector and uses `alloc`.
//! Import [`UnivariatePoly`] or [`MultilinearPoly`] to evaluate a polynomial
//! in its own field or in an extension.
//!
//! | Polynomial | Coefficients | Evaluations |
//! | --- | --- | --- |
//! | Univariate | [Ascending powers of one variable](UnivariateCoefficientPolynomial) | [Values at distinct points in the supplied order](UnivariateEvaluationPolynomial) |
//! | Multilinear | [One coefficient per subset of variables](MultilinearCoefficientPolynomial) | [One value per Boolean vertex](MultilinearEvaluationPolynomial) |
//!
//! Univariate conversions use Horner evaluation and Newton interpolation.
//! Multilinear conversions use subset sums and Möbius inversion in place.
//!
//! # Folding a multilinear extension
//!
//! The first coordinate `x_0` is the least significant bit of the table index.
//! For two variables, the points `(x_0, x_1)` appear in the order
//! `(0, 0)`, `(1, 0)`, `(0, 1)`, `(1, 1)`. Folding each pair fixes `x_0`
//! and leaves a table indexed by `x_1`.
//!
//! ```
//! use kyet_field::{F2, Field, Tower2};
//! use kyet_polynomial::{MultilinearEvaluationPolynomial, MultilinearPoly};
//!
//! // p(x_0, x_1) = x_0 * (1 - x_1) is one only at (1, 0) on the cube.
//! let (zero, one) = (F2::ZERO, F2::ONE);
//! let p = MultilinearEvaluationPolynomial::from_evaluations(vec![zero, one, zero, zero])
//!     .unwrap();
//! let r = Tower2::new(zero, one);
//! let bound = p.fold_ext(r).unwrap();
//! assert_eq!(bound.evaluations(), &[r, Tower2::ZERO]);
//! let value = bound.evaluate(&[r]).unwrap();
//! assert_eq!(value, p.evaluate_ext(&[r, r]).unwrap());
//! assert_eq!(value, r * (Tower2::ONE - r));
//! ```
//!
//! Use [`MultilinearEvaluationPolynomial::fold_in_place`] to reuse a table
//! when the challenge is in the same field. For several tables evaluated at
//! the same point, [`equality_hypercube`] gives reusable interpolation weights.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod equality;
mod multilinear;
mod univariate;

pub use equality::{equality_hypercube, evaluate_equality};
pub use multilinear::{
    MultilinearCoefficientPolynomial, MultilinearEvaluationPolynomial, MultilinearPoly,
    PointDimensionError,
};
pub use univariate::{
    UnivariateCoefficientPolynomial, UnivariateEvaluationError, UnivariateEvaluationPolynomial,
    UnivariatePoly,
};
