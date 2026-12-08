use alloc::vec::Vec;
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
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnivariateCoefficientPolynomial<F: Field> {
    coefficients: Vec<F>,
}

impl<F: Field> UnivariateCoefficientPolynomial<F> {
    /// Takes ownership of coefficients and removes trailing zeros in place.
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

    // TODO: Add dense arithmetic, division with remainder, and interpolation
    // once their consumers establish the required interfaces.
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
