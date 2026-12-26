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
//! Unstructured univariate conversions use Horner evaluation and Newton interpolation.
//! On affine binary subspaces, [`AdditiveNtt`] evaluates and interpolates
//! polynomials in the normalized novel basis or the monomial basis. It also
//! supports systematic Reed–Solomon extension and interleaved transforms.
//! For repeated binary-field calls, [`PreparedBinaryNtt`] splits the factors of
//! each radix-four layer into short tables on arbitrary affine domains. The
//! optional `parallel` feature distributes large prepared transforms over Rayon.
//! Multilinear conversions use subset sums and Möbius inversion in place.
//!
//! [`PreparedMonomialConversion`] reuses Taylor expansion tables on general domains.
//! For interleaved transforms on public Tower8 or Tower16 domains,
//! [`TowerBatchNtt`] reuses a byte-field table across calls.
//! For up to 512 points on an unshifted Cantor domain, [`PreparedTowerNtt`]
//! evaluates and interpolates full Tower64 or Tower128 words without scratch.
//!
//! # Evaluating on a binary subspace
//!
//! [`AdditiveNtt::evaluate`] takes ordinary monomial coefficients.
//! [`AdditiveNtt::forward`] takes coefficients in the plan's normalized basis.
//! [`AdditiveNtt::extend`] starts with values on the first power-of-two prefix.
//!
//! ```
//! use kyet_field::{Binary64 as F, Field};
//! use kyet_polynomial::{AdditiveNtt, UnivariateCoefficientPolynomial as Poly};
//!
//! let plan = AdditiveNtt::<F>::cantor(3, F::from_bits(27).unwrap()).unwrap();
//! let p = Poly::from_coefficients(vec![F::ONE, F::ZERO, F::ONE]);
//! let values = plan.evaluate(&p).unwrap();
//! let mut encoded = [F::ZERO; 8];
//! // Four distinct samples determine this quadratic.
//! plan.extend(&values[..4], &mut encoded).unwrap();
//! assert_eq!(encoded.as_slice(), values);
//! assert_eq!(plan.interpolate(values).unwrap(), p);
//! ```
//!
//! # Arithmetic
//!
//! Borrow univariate coefficient polynomials to add, subtract or multiply them.
//! [Long division](UnivariateCoefficientPolynomial::div_rem) returns both
//! polynomials and rejects a zero divisor. For a divisor `X - r`, use
//! [synthetic division](UnivariateCoefficientPolynomial::div_by_linear).
//!
//! ```
//! use kyet_field::{Binary64, Field};
//! use kyet_polynomial::UnivariateCoefficientPolynomial as Poly;
//!
//! let x = Poly::from_coefficients(vec![Binary64::ZERO, Binary64::ONE]);
//! let divisor = &x + &Poly::one();
//! let dividend = &(&x * &divisor) + &Poly::one();
//! assert_eq!(dividend.div_rem(&divisor), Some((x, Poly::one())));
//! assert_eq!(dividend.div_rem(&Poly::zero()), None);
//! ```
//!
//! Import [`MultilinearPoly`] for `zero(num_vars)`, `one(num_vars)` and
//! [`constant(num_vars, value)`](MultilinearPoly::constant) in either basis.
//! Both multilinear bases support `checked_add`, `checked_sub`, `scale` and
//! `linear_combination`. All operands must have the same number of variables.
//! [Pointwise multiplication](MultilinearEvaluationPolynomial::pointwise_mul)
//! multiplies values at Boolean vertices and returns their multilinear extension.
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

mod additive;
mod equality;
mod multilinear;
mod univariate;

pub use additive::PreparedBinaryNtt;
pub use additive::PreparedMonomialConversion;
pub use additive::PreparedTowerNtt;
pub use additive::{AdditiveNtt, AdditiveNttError, TowerBatchNtt};
pub use equality::{equality_hypercube, evaluate_equality};
pub use multilinear::{
    MultilinearArithmeticError, MultilinearCoefficientPolynomial, MultilinearEvaluationPolynomial,
    MultilinearPoly, PointDimensionError,
};
pub use univariate::{
    UnivariateCoefficientPolynomial, UnivariateEvaluationError, UnivariateEvaluationPolynomial,
    UnivariatePoly,
};
