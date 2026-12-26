//! CPU control for one-product equality expansion.

use kyet_field::{Field, Quadratic128};

/// Returns Boolean-cube equality weights using one product per parent.
///
/// Coordinate zero is the least significant index bit. The empty point
/// gives a single weight of one. Allocates one vector of `2^point.len()`
/// elements with constant scratch space.
///
/// # Panics
///
/// Panics if the output byte length exceeds `isize::MAX`.
pub fn one_product(point: &[Quadratic128]) -> Vec<Quadratic128> {
    let len = 1usize
        .checked_shl(point.len().try_into().expect("point too long"))
        .expect("weight count overflow");
    let mut weights = Vec::with_capacity(len);
    weights.push(Quadratic128::ONE);
    for &r in point {
        // w(1-r) = w + wr in characteristic two. Appending the bit-one
        // children places the current coordinate above all previous bits.
        for i in 0..weights.len() {
            let child = weights[i] * r;
            weights[i] += child;
            weights.push(child);
        }
    }
    weights
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyet_field::Binary64;

    fn check(point: &[Quadratic128]) {
        let weights = one_product(point);
        assert_eq!(weights, kyet_polynomial::equality_hypercube(point).unwrap());
        let sum = weights.into_iter().fold(Quadratic128::ZERO, |a, b| a + b);
        assert_eq!(sum, Quadratic128::ONE);
    }

    #[test]
    fn expansion_preserves_mass_and_coordinate_order() {
        check(&[]);
        for vertex in 0..16 {
            let point = [1, 2, 4, 8].map(|mask| {
                if vertex & mask == 0 {
                    Quadratic128::ZERO
                } else {
                    Quadratic128::ONE
                }
            });
            check(&point);
            assert_eq!(one_product(&point)[vertex], Quadratic128::ONE);
        }
        let mut state = 42u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            Binary64::from_bits(state).unwrap()
        };
        let mut point = Vec::new();
        for _ in 0..12 {
            point.push(Quadratic128::new(next(), next()));
            check(&point);
        }
    }
}
