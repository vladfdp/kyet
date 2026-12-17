use alloc::vec::Vec;
use kyet_field::Field;

use crate::PointDimensionError;

/// Evaluates `eq(x, y) = ∏ᵢ (xᵢ yᵢ + (1 - xᵢ)(1 - yᵢ))`.
///
/// On Boolean points the result is one if the points agree and zero otherwise.
/// Away from the cube this computes the polynomial extension of that indicator.
///
/// Returns an error if the lengths differ, using `x.len()` as the expected
/// length. The empty product is one. Uses constant scratch space.
pub fn evaluate_equality<F: Field>(x: &[F], y: &[F]) -> Result<F, PointDimensionError> {
    PointDimensionError::check(x.len(), y.len())?;
    Ok(x.iter().zip(y).fold(F::ONE, |product, (&left, &right)| {
        product * (left * right + (F::ONE - left) * (F::ONE - right))
    }))
}

/// Returns all `2^point.len()` interpolation weights for a multilinear extension.
///
/// Entry `i` is [`evaluate_equality`] at `point` and the vertex whose
/// coordinate `j` is bit `j` of `i`. Taking the dot product with the values
/// of a [`crate::MultilinearEvaluationPolynomial`] evaluates it at `point`.
///
/// The empty point yields `[F::ONE]`. Returns `None` if the length overflows
/// or storage cannot be reserved. Uses one output vector and constant scratch.
///
/// ```
/// use kyet_field::{Binary64, Field};
/// use kyet_polynomial::equality_hypercube;
///
/// let (zero, one) = (Binary64::ZERO, Binary64::ONE);
/// let r = Binary64::from_bits(2).unwrap();
/// // Fixing x_1 = 1 leaves only vertices (0, 1) and (1, 1).
/// let weights = equality_hypercube(&[r, one]).unwrap();
/// assert_eq!(weights, [zero, zero, one - r, r]);
/// ```
pub fn equality_hypercube<F: Field>(point: &[F]) -> Option<Vec<F>> {
    let len = 1usize.checked_shl(point.len().try_into().ok()?)?;
    let mut evaluations = Vec::new();
    evaluations.try_reserve_exact(len).ok()?;
    evaluations.push(F::ONE);

    for &coordinate in point {
        let complement = F::ONE - coordinate;
        // The new bit is the most significant, so append the bit-one half.
        for i in 0..evaluations.len() {
            let weight = evaluations[i];
            evaluations[i] = weight * complement;
            evaluations.push(weight * coordinate);
        }
    }
    Some(evaluations)
}
