use alloc::{vec, vec::Vec};
use core::{
    fmt,
    ops::{Add, Mul, Sub},
};
use kyet_field::{ExtensionField, Field};

/// A univariate polynomial over `F`.
pub trait UnivariatePoly<F: Field> {
    /// Returns the degree, or `None` for the zero polynomial.
    fn degree(&self) -> Option<usize>;

    /// Evaluates the polynomial at a base-field point.
    fn evaluate(&self, point: F) -> F;

    /// Evaluates at an extension-field point using the chosen embedding of `F`.
    fn evaluate_ext<E: ExtensionField<F>>(&self, point: E) -> E;
}

/// A univariate polynomial stored as dense monomial coefficients in ascending
/// degree order.
///
/// A nonempty coefficient vector ends with a nonzero coefficient. The empty
/// vector represents the zero polynomial.
///
/// Both [`UnivariatePoly::evaluate`] and [`UnivariatePoly::evaluate_ext`] use
/// Horner's method with constant scratch space.
///
/// Use `&p + &q`, `&p - &q` and `&p * &q` for arithmetic with borrowed
/// polynomials. Each operation allocates at most one result vector and
/// removes trailing zeros, including when leading terms cancel.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnivariateCoefficientPolynomial<F: Field> {
    coefficients: Vec<F>,
}

impl<F: Field> UnivariateCoefficientPolynomial<F> {
    /// Returns the zero polynomial without allocating.
    pub fn zero() -> Self {
        Self {
            coefficients: Vec::new(),
        }
    }

    /// Returns the constant polynomial one, allocating one coefficient.
    pub fn one() -> Self {
        Self::constant(F::ONE)
    }

    /// Returns a constant, allocating one coefficient only for a nonzero value.
    pub fn constant(value: F) -> Self {
        if value.is_zero() {
            Self::zero()
        } else {
            Self {
                coefficients: vec![value],
            }
        }
    }

    /// Takes ownership of coefficients and removes trailing zeros in place.
    ///
    /// Entry `i` multiplies `X^i`. Zeros below the leading term retain their
    /// positions, so `[a, 0, b]` represents `a + b*X^2`.
    pub fn from_coefficients(mut coefficients: Vec<F>) -> Self {
        while coefficients.last().is_some_and(Field::is_zero) {
            coefficients.pop();
        }
        Self { coefficients }
    }

    /// Borrows the normalized coefficients in ascending degree order.
    pub fn coefficients(&self) -> &[F] {
        &self.coefficients
    }

    /// Returns the product by a scalar in linear time.
    ///
    /// Allocates one result vector. A zero scalar returns zero without allocating.
    pub fn scale(&self, scalar: F) -> Self {
        if scalar.is_zero() {
            return Self::zero();
        }
        Self {
            coefficients: self.coefficients.iter().map(|&c| c * scalar).collect(),
        }
    }

    /// Returns the quotient and remainder by [polynomial long division].
    ///
    /// Returns `None` for a zero divisor. Otherwise `p = q * divisor + r`
    /// with `r` zero or of smaller degree than the divisor. A smaller
    /// dividend gives a zero quotient and a copy of the dividend.
    ///
    /// For a dividend of length `n` and a divisor of degree `d < n`, uses
    /// at most one inversion and `O((n - d) * (d + 1))` field operations.
    /// The two output buffers hold `n` coefficients in total before trimming.
    /// Additional scratch is constant.
    ///
    /// [polynomial long division]: https://en.wikipedia.org/wiki/Polynomial_long_division
    pub fn div_rem(&self, divisor: &Self) -> Option<(Self, Self)> {
        let (&leading, lower) = divisor.coefficients.split_last()?;
        if self.coefficients.len() <= lower.len() {
            return Some((Self::zero(), self.clone()));
        }
        let inverse = if leading.is_one() {
            F::ONE
        } else {
            leading.try_inverse()?
        };
        let (low, high) = self.coefficients.split_at(lower.len());
        let mut remainder = low.to_vec();
        let mut quotient = high.to_vec();

        // The two buffers initially store the dividend in ascending order.
        // Each cancelled leading term frees its slot for a quotient coefficient.
        for i in (0..quotient.len()).rev() {
            let factor = quotient[i] * inverse;
            quotient[i] = factor;
            // Subtract the shifted divisor from the d slots just below it.
            let prefix = remainder.iter_mut().chain(&mut quotient[..i]);
            for (slot, &coefficient) in prefix.rev().zip(lower.iter().rev()) {
                *slot -= factor * coefficient;
            }
        }
        Some((
            Self::from_coefficients(quotient),
            Self::from_coefficients(remainder),
        ))
    }

    /// Returns the quotient by `X - r` and the scalar remainder `self(r)`.
    ///
    /// [Synthetic division] uses linear time, one output vector with one
    /// fewer coefficient and constant scratch. A constant (including zero)
    /// yields a zero quotient and its value without allocating.
    ///
    /// [Synthetic division]: https://en.wikipedia.org/wiki/Synthetic_division
    ///
    /// ```
    /// use kyet_field::{F2, Field};
    /// use kyet_polynomial::UnivariateCoefficientPolynomial as Poly;
    ///
    /// // X² + X + 1 = (X - 1)X + 1 over F₂.
    /// let p = Poly::from_coefficients(vec![F2::ONE; 3]);
    /// let (q, remainder) = p.div_by_linear(F2::ONE);
    /// assert_eq!(q.coefficients(), &[F2::ZERO, F2::ONE]);
    /// assert_eq!(remainder, F2::ONE);
    /// ```
    pub fn div_by_linear(&self, r: F) -> (Self, F) {
        let Some((&leading, lower)) = self.coefficients.split_last() else {
            return (Self::zero(), F::ZERO);
        };
        let mut quotient = vec![F::ZERO; lower.len()];
        let mut remainder = leading;
        for (slot, &coefficient) in quotient.iter_mut().zip(lower).rev() {
            *slot = remainder;
            remainder = remainder * r + coefficient;
        }
        (Self::from_coefficients(quotient), remainder)
    }

    /// Combines coefficients of equal degree, treating absent terms as zero.
    fn combine(&self, rhs: &Self, op: impl Fn(F, F) -> F) -> Self {
        let len = self.coefficients.len().max(rhs.coefficients.len());
        let coefficients = (0..len)
            .map(|i| {
                let a = self.coefficients.get(i).copied().unwrap_or(F::ZERO);
                let b = rhs.coefficients.get(i).copied().unwrap_or(F::ZERO);
                op(a, b)
            })
            .collect();
        Self::from_coefficients(coefficients)
    }

    /// Evaluates this polynomial on the given points in their supplied order.
    ///
    /// The result must contain enough information to recover the polynomial.
    /// Returns [`UnivariateEvaluationError::TooFewPoints`] for fewer points than
    /// normalized coefficients or [`UnivariateEvaluationError::DuplicatePoint`]
    /// for a repeated point. Only the zero polynomial accepts an empty domain.
    ///
    /// Uses pairwise domain validation and independent Horner evaluations.
    /// Keeps the supplied points and allocates one vector for the values.
    ///
    /// ```
    /// use kyet_field::{Binary64, Field};
    /// use kyet_polynomial::UnivariateCoefficientPolynomial;
    ///
    /// let (zero, one) = (Binary64::ZERO, Binary64::ONE);
    /// let x = Binary64::from_bits(2).unwrap();
    /// let p = UnivariateCoefficientPolynomial::from_coefficients(vec![one, one, zero]);
    /// assert_eq!(p.coefficients(), &[one, one]); // p(t) = 1 + t
    /// let table = p.to_evaluations(vec![x, one, zero]).unwrap();
    /// assert_eq!(table.evaluations(), &[one + x, zero, one]);
    /// assert_eq!(table.into_coefficients(), p);
    /// ```
    pub fn to_evaluations(
        &self,
        points: Vec<F>,
    ) -> Result<UnivariateEvaluationPolynomial<F>, UnivariateEvaluationError> {
        if points.len() < self.coefficients.len() {
            return Err(UnivariateEvaluationError::TooFewPoints {
                required: self.coefficients.len(),
                actual: points.len(),
            });
        }
        check_distinct_points(&points)?;

        // TODO: Accelerate multipoint evaluation on structured domains.
        let evaluations = points.iter().map(|&point| self.evaluate(point)).collect();
        Ok(UnivariateEvaluationPolynomial {
            points,
            evaluations,
        })
    }
}

impl<F: Field> Add for &UnivariateCoefficientPolynomial<F> {
    type Output = UnivariateCoefficientPolynomial<F>;

    /// Adds in linear time, allocating room for the longer input.
    fn add(self, rhs: Self) -> Self::Output {
        self.combine(rhs, |a, b| a + b)
    }
}

impl<F: Field> Sub for &UnivariateCoefficientPolynomial<F> {
    type Output = UnivariateCoefficientPolynomial<F>;

    /// Subtracts in linear time, allocating room for the longer input.
    fn sub(self, rhs: Self) -> Self::Output {
        self.combine(rhs, |a, b| a - b)
    }
}

impl<F: Field> Mul for &UnivariateCoefficientPolynomial<F> {
    type Output = UnivariateCoefficientPolynomial<F>;

    /// Multiplies by schoolbook convolution.
    ///
    /// For nonempty inputs of lengths `m` and `n`, uses `m * n` field
    /// products and one `m + n - 1` element output. A zero input returns
    /// zero without allocating.
    fn mul(self, rhs: Self) -> Self::Output {
        if self.coefficients.is_empty() || rhs.coefficients.is_empty() {
            return Self::Output::zero();
        }
        let mut product = vec![F::ZERO; self.coefficients.len() + rhs.coefficients.len() - 1];
        for (i, &a) in self.coefficients.iter().enumerate() {
            for (slot, &b) in product[i..].iter_mut().zip(&rhs.coefficients) {
                *slot += a * b;
            }
        }
        Self::Output::from_coefficients(product)
    }
}

impl<F: Field> UnivariatePoly<F> for UnivariateCoefficientPolynomial<F> {
    fn degree(&self) -> Option<usize> {
        self.coefficients.len().checked_sub(1)
    }

    fn evaluate(&self, point: F) -> F {
        self.coefficients
            .iter()
            .rfold(F::ZERO, |value, &coefficient| value * point + coefficient)
    }

    fn evaluate_ext<E: ExtensionField<F>>(&self, point: E) -> E {
        self.coefficients
            .iter()
            .rfold(E::ZERO, |value, &coefficient| {
                (value * point).add_base(coefficient)
            })
    }
}

/// An invalid domain or evaluation table for a univariate polynomial.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnivariateEvaluationError {
    /// The number of points differs from the number of evaluations.
    LengthMismatch {
        /// The number of points.
        points: usize,
        /// The number of evaluations.
        evaluations: usize,
    },
    /// Two domain points are equal.
    DuplicatePoint {
        /// The first index holding the repeated point.
        first: usize,
        /// The index at which the point repeats.
        second: usize,
    },
    /// The domain is too small to recover the coefficient polynomial.
    TooFewPoints {
        /// The number of normalized coefficients.
        required: usize,
        /// The number of points supplied.
        actual: usize,
    },
}

impl fmt::Display for UnivariateEvaluationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::LengthMismatch {
                points,
                evaluations,
            } => write!(f, "expected {points} evaluations, received {evaluations}"),
            Self::DuplicatePoint { first, second } => {
                write!(
                    f,
                    "evaluation points at indices {first} and {second} are equal"
                )
            }
            Self::TooFewPoints { required, actual } => {
                write!(
                    f,
                    "expected at least {required} evaluation points, received {actual}"
                )
            }
        }
    }
}

impl core::error::Error for UnivariateEvaluationError {}

/// A univariate polynomial stored as evaluations on an ordered domain.
///
/// For `n` distinct points, this represents the unique polynomial with at most
/// `n` normalized monomial coefficients that agrees with all the evaluations.
/// Empty points and evaluations represent the zero polynomial.
///
/// Evaluating at a stored point uses a linear search. For repeated evaluation
/// elsewhere, use [`Self::into_coefficients`] once to avoid interpolating on
/// every call.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnivariateEvaluationPolynomial<F: Field> {
    points: Vec<F>,
    evaluations: Vec<F>,
}

impl<F: Field> UnivariateEvaluationPolynomial<F> {
    /// Takes ownership of distinct points and their corresponding evaluations.
    ///
    /// Entry `evaluations[i]` is the value at `points[i]`. Preserves both
    /// vectors in their supplied order and checks distinctness by pairwise
    /// comparison. Returns [`UnivariateEvaluationError::LengthMismatch`] for
    /// unequal lengths or [`UnivariateEvaluationError::DuplicatePoint`] for
    /// a repeated point.
    pub fn from_evaluations(
        points: Vec<F>,
        evaluations: Vec<F>,
    ) -> Result<Self, UnivariateEvaluationError> {
        if points.len() != evaluations.len() {
            return Err(UnivariateEvaluationError::LengthMismatch {
                points: points.len(),
                evaluations: evaluations.len(),
            });
        }
        check_distinct_points(&points)?;
        Ok(Self {
            points,
            evaluations,
        })
    }

    /// Borrows the distinct domain points in the supplied order.
    pub fn points(&self) -> &[F] {
        &self.points
    }

    /// Borrows the evaluations in domain order.
    pub fn evaluations(&self) -> &[F] {
        &self.evaluations
    }

    /// Interpolates in quadratic time and returns normalized monomial coefficients.
    ///
    /// Uses Newton divided differences and then expands the Newton basis in
    /// place. Reuses the evaluation vector with constant additional scratch.
    pub fn into_coefficients(self) -> UnivariateCoefficientPolynomial<F> {
        let Self {
            points,
            evaluations: mut coefficients,
        } = self;
        divided_differences(&points, &mut coefficients);

        // Expand each nested Newton factor (X - points[i]) from the inside out.
        // Going left to right keeps the next higher coefficient intact until read.
        for i in (0..points.len().saturating_sub(1)).rev() {
            for j in i..coefficients.len() - 1 {
                let higher = coefficients[j + 1];
                coefficients[j] -= points[i] * higher;
            }
        }
        UnivariateCoefficientPolynomial::from_coefficients(coefficients)
    }

    fn newton_coefficients(&self) -> Vec<F> {
        let mut coefficients = self.evaluations.clone();
        divided_differences(&self.points, &mut coefficients);
        coefficients
    }
}

impl<F: Field> UnivariatePoly<F> for UnivariateEvaluationPolynomial<F> {
    /// Computes divided differences in quadratic time using one scratch vector.
    fn degree(&self) -> Option<usize> {
        // The Newton basis element at index i is monic of degree i.
        self.newton_coefficients()
            .iter()
            .rposition(|coefficient| !coefficient.is_zero())
    }

    /// Searches the domain without allocating. A miss requires quadratic-time
    /// interpolation with one scratch vector of `points.len()` field elements.
    fn evaluate(&self, point: F) -> F {
        if let Some(index) = self.points.iter().position(|&node| node == point) {
            return self.evaluations[index];
        }

        self.newton_coefficients()
            .iter()
            .zip(&self.points)
            .rfold(F::ZERO, |value, (&coefficient, &node)| {
                value * (point - node) + coefficient
            })
    }

    /// Interpolates in quadratic time using one base-field scratch vector,
    /// then evaluates the Newton form over the extension field.
    fn evaluate_ext<E: ExtensionField<F>>(&self, point: E) -> E {
        self.newton_coefficients()
            .iter()
            .zip(&self.points)
            .rfold(E::ZERO, |value, (&coefficient, &node)| {
                (value * point.add_base(-node)).add_base(coefficient)
            })
    }
}

fn check_distinct_points<F: Field>(points: &[F]) -> Result<(), UnivariateEvaluationError> {
    for (second, point) in points.iter().enumerate() {
        if let Some(first) = points[..second].iter().position(|earlier| earlier == point) {
            return Err(UnivariateEvaluationError::DuplicatePoint { first, second });
        }
    }
    Ok(())
}

/// Replaces the values at `points` with the polynomial's Newton coefficients.
fn divided_differences<F: Field>(points: &[F], values: &mut [F]) {
    // TODO: Accelerate interpolation on structured domains or with fast
    // multipoint algorithms for arbitrary points.
    for order in 1..values.len() {
        // Walk backwards so each pair still holds values from the previous pass.
        for end in (order..values.len()).rev() {
            values[end] = (values[end] - values[end - 1]) / (points[end] - points[end - order]);
        }
    }
}
