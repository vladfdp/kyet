//! Univariate and multilinear polynomial primitives over scalar fields.
//!
//! Both kinds of polynomials support dense monomial coefficients and dense
//! evaluations. Univariate evaluations use ordered distinct field points, and
//! multilinear evaluations use the Boolean hypercube. Reference conversions
//! use Horner evaluation and Newton interpolation for univariate polynomials,
//! and subset sums and Möbius inversion for multilinear polynomials.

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
