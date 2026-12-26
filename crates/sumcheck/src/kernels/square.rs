//! Coefficient squaring in characteristic two.

use kyet_field::BinaryField;

/// Writes the square of a degree-bounded polynomial to disjoint scratch.
/// Cross terms cancel, including those at odd powers. A recycled range
/// may hold a previous gate's values, so every odd slot is overwritten.
pub(crate) fn write<F: BinaryField>(values: &mut [F], src: usize, dest: usize, degree: usize) {
    debug_assert!(src + degree < dest || dest + 2 * degree < src);
    for i in 0..degree {
        values[dest + 2 * i] = values[src + i].square();
        values[dest + 2 * i + 1] = F::ZERO;
    }
    values[dest + 2 * degree] = values[src + degree].square();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Circuit, Gate::*, kernels::scratch::Scheduled, round::Round};
    use alloc::vec;
    use kyet_field::{Binary64 as B, Field, Quadratic128 as Q};
    use kyet_polynomial::UnivariatePoly;

    #[test]
    fn overwrites_odd_terms_in_either_storage_order() {
        let y = Q::new(B::ONE, B::ONE);
        let source = [y, Q::ZERO, y + Q::ONE];
        for (src, dest) in [(0, 3), (5, 0)] {
            let mut values = [Q::ONE; 8];
            values[src..src + 3].copy_from_slice(&source);
            write(&mut values, src, dest, 2);
            assert_eq!(&values[src..src + 3], &source);
            assert_eq!(
                &values[dest..dest + 5],
                &[
                    y * y,
                    Q::ZERO,
                    Q::ZERO,
                    Q::ZERO,
                    (y + Q::ONE) * (y + Q::ONE)
                ]
            );
        }
    }

    #[test]
    fn output_shared_and_cancelled_squares_match_convolution() {
        let y = Q::new(B::ZERO, B::ONE);
        let gates = vec![
            Input(0),
            Input(1),
            Mul(0, 0),
            Mul(2, 1),
            Add(2, 3),
            Mul(4, 4),
            Add(5, 5),
            Constant(y),
            Mul(7, 7),
        ];
        let rows = [
            [(y, Q::ZERO), (Q::ONE, y)],
            [(Q::ONE, Q::ZERO), (y, y)],
            [(Q::ZERO, y), (Q::ZERO, Q::ONE)],
        ];
        for output in [2, 4, 5, 6, 8] {
            let c = Circuit::new(2, gates.clone(), output).unwrap();
            let mut full = Round::new(&c);
            let mut squares = Round::with_squares(&c);
            for pairs in &rows {
                full.push(pairs);
                squares.push(pairs);
            }
            let expected = full.finish();
            let result = squares.finish();
            assert_eq!(result, expected);
            let mut at_y = Q::ZERO;
            for pairs in rows {
                let [a, b] = pairs.map(|(x, z)| x + y * (z - x));
                let shared = a * a + a * a * b;
                at_y += match output {
                    2 => a * a,
                    4 => shared,
                    5 => shared * shared,
                    6 => Q::ZERO,
                    _ => y * y,
                };
            }
            assert_eq!(result.evaluate(y), at_y);
            let sum = expected.evaluate(Q::ZERO) + expected.evaluate(Q::ONE);
            for claim in [None, Some(sum)] {
                let mut scheduled = Scheduled::with_squares(&c, claim);
                for pairs in &rows {
                    scheduled.push(pairs);
                }
                assert_eq!(scheduled.finish(), expected);
            }
        }
    }
}
