use alloc::vec::Vec;
use kyet_field::Field;

use crate::PointDimensionError;

/// Evaluates `eq(x, y) = ∏ᵢ (xᵢ yᵢ + (1 - xᵢ)(1 - yᵢ))`.
///
/// Returns an error if the lengths differ, using `x.len()` as the expected
/// length. The empty product is one. Both points may lie in an extension field.
pub fn evaluate_equality<F: Field>(x: &[F], y: &[F]) -> Result<F, PointDimensionError> {
    PointDimensionError::check(x.len(), y.len())?;
    Ok(x.iter().zip(y).fold(F::ONE, |product, (&left, &right)| {
        product * (left * right + (F::ONE - left) * (F::ONE - right))
    }))
}

/// Evaluates `eq(point, ·)` over the Boolean hypercube.
///
/// Variable `i` is bit `i` of the evaluation index, and the empty point yields
/// `[F::ONE]`. Returns `None` if the result length overflows or storage cannot
/// be reserved. Uses one output vector and constant additional scratch space.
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
