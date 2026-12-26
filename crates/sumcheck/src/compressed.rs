//! Fixed-width round messages over fields of characteristic two.

use alloc::{vec, vec::Vec};
use kyet_field::BinaryField;
use kyet_polynomial::UnivariatePoly;

use crate::{Error, RoundPolynomial, expression::MAX_DEGREE};

/// A padded coefficient message with its linear term omitted.
///
/// The agreed bound `d` fixes the length to `max(1,d)`. Elements are
/// `c₀, c₂, …, c_d`. A constant round still sends `c₀`. This describes
/// field elements only and defines no byte encoding or transcript.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompressedRound<F>(Vec<F>);

impl<F: BinaryField> CompressedRound<F> {
    /// Packs a completed polynomial, allocating the agreed width.
    ///
    /// Rejects a degree above the bound and bounds above 1,024.
    pub fn encode(g: &RoundPolynomial<F>, bound: usize) -> Result<Self, Error> {
        if bound > MAX_DEGREE {
            return Err(Error::ResourceLimit);
        }
        if g.degree().is_some_and(|degree| degree > bound) {
            return Err(Error::Degree);
        }
        let mut elements = vec![F::ZERO; bound.max(1)];
        for (i, &c) in g.coefficients().iter().enumerate() {
            if i != 1 {
                elements[i.saturating_sub(1)] = c;
            }
        }
        Ok(Self(elements))
    }

    /// Takes ownership of untrusted elements. Width checks occur on decoding.
    ///
    /// For an external message, enforce the agreed width `max(1, d)` before
    /// allocating its element buffer.
    pub fn from_elements(elements: Vec<F>) -> Self {
        Self(elements)
    }

    /// Borrows the transmitted elements, including any padding.
    pub fn elements(&self) -> &[F] {
        &self.0
    }

    /// Reconstructs a full polynomial from the public bound and running sum.
    ///
    /// Rejects bounds above 1,024, wrong widths and a nonzero sum for
    /// degree zero. Allocates `bound + 1` elements. For positive degree
    /// the endpoint equation holds by construction. The final independent
    /// evaluation remains necessary even for correctly sized messages.
    pub fn decode(&self, bound: usize, claim: F) -> Result<RoundPolynomial<F>, Error> {
        if bound > MAX_DEGREE {
            return Err(Error::ResourceLimit);
        }
        if self.0.len() != bound.max(1) {
            return Err(Error::Width);
        }
        if bound == 0 && !claim.is_zero() {
            return Err(Error::Endpoints);
        }
        let mut coefficients = vec![F::ZERO; bound + 1];
        coefficients[0] = self.0[0];
        if bound > 0 {
            coefficients[2..].copy_from_slice(&self.0[1..]);
            coefficients[1] = self.0[1..].iter().fold(claim, |s, &x| s + x);
        }
        Ok(RoundPolynomial::from_coefficients(coefficients))
    }
}
