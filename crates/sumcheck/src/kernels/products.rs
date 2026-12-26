//! Product shortcuts apply only to the whole output, never a subexpression.

use alloc::vec;
use kyet_field::{Field, Quadratic128 as Q};

use crate::{Circuit, Gate, ProductKernel, RoundPolynomial};

fn input(circuit: &Circuit<Q>, id: usize) -> Option<usize> {
    if let Gate::Input(i) = circuit.gates()[id] {
        Some(i)
    } else {
        None
    }
}

fn product(circuit: &Circuit<Q>, id: usize) -> Option<[usize; 2]> {
    let Gate::Mul(a, b) = circuit.gates()[id] else {
        return None;
    };
    Some([input(circuit, a)?, input(circuit, b)?])
}

pub(crate) struct Products {
    factors: [usize; 2],
    claim: Option<Q>,
    at_zero: Q,
    at_one: Q,
    leading: Q,
}

impl Products {
    pub(crate) fn new(
        circuit: &Circuit<Q>,
        method: ProductKernel,
        claim: Option<Q>,
    ) -> Option<Self> {
        let claim = match method {
            ProductKernel::QuadraticThree => None,
            ProductKernel::QuadraticClaim => Some(claim?),
            _ => return None,
        };
        Some(Self {
            factors: product(circuit, circuit.output())?,
            claim,
            at_zero: Q::ZERO,
            at_one: Q::ZERO,
            leading: Q::ZERO,
        })
    }

    pub(crate) fn push(&mut self, pairs: &[(Q, Q)]) {
        let [i, j] = self.factors;
        let (a, a1) = pairs[i];
        let (b, b1) = pairs[j];
        self.at_zero += a * b;
        self.leading += (a + a1) * (b + b1);
        if self.claim.is_none() {
            self.at_one += a1 * b1;
        }
    }

    pub(crate) fn finish(self) -> RoundPolynomial<Q> {
        let sum = self.claim.unwrap_or(self.at_zero + self.at_one);
        RoundPolynomial::from_coefficients(vec![self.at_zero, sum + self.leading, self.leading])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Gate::*, ProductKernel::*};
    use kyet_field::Tower128;

    // Enumerate subsets instead of multiplying intermediate polynomials.
    fn check<const D: usize>(
        circuit: &Circuit<Q>,
        rows: &[[(Q, Q); D]],
        methods: &[ProductKernel],
    ) {
        let mut expected = vec![Q::ZERO; D + 1];
        for row in rows {
            for subset in 0..1usize << D {
                let mut term = Q::ONE;
                for (i, &(a, b)) in row.iter().enumerate() {
                    term *= if subset & (1 << i) == 0 { a } else { b - a };
                }
                expected[subset.count_ones() as usize] += term;
            }
        }
        let claim = expected[1..].iter().fold(Q::ZERO, |s, &x| s + x);
        let full = RoundPolynomial::from_coefficients(expected);
        for &method in methods {
            let mut kernel = Products::new(circuit, method, Some(claim)).unwrap();
            for row in rows {
                kernel.push(row);
            }
            assert_eq!(kernel.finish(), full);
        }
    }

    fn small_fields<const D: usize>(circuit: &Circuit<Q>, methods: &[ProductKernel]) {
        // The bottom tower layers embed GF(4) and GF(16) into Q.
        let field: [Q; 16] =
            core::array::from_fn(|i| Tower128::from_bits(i as u128).unwrap().to_quadratic());
        for case in 0..16usize.pow(D as u32) {
            let row = core::array::from_fn::<_, D, _>(|i| {
                let bits = case >> (4 * i);
                (field[bits & 3], field[(bits >> 2) & 3])
            });
            check(circuit, &[row], methods);
        }
        let mut seed = 0x681b_215e_56ee_2189u64;
        let mut sample = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            field[(seed >> 60) as usize]
        };
        for _ in 0..10_000 {
            let rows: [[_; D]; 2] =
                core::array::from_fn(|_| core::array::from_fn(|_| (sample(), sample())));
            check(circuit, &rows, methods);
        }
    }

    #[test]
    fn quadratic_all_affine_pairs_and_seeded_rounds() {
        let c = Circuit::new(2, vec![Input(1), Input(0), Mul(0, 1)], 2).unwrap();
        small_fields::<2>(&c, &[QuadraticThree, QuadraticClaim]);
        assert!(Products::new(&c, QuadraticClaim, None).is_none());
        let mut k = Products::new(&c, QuadraticThree, None).unwrap();
        k.push(&[(Q::ZERO, Q::ONE); 2]);
        assert_eq!(k.finish().coefficients(), &[Q::ZERO, Q::ZERO, Q::ONE]);
        let sum = Circuit::new(2, vec![Input(0), Input(1), Mul(0, 1), Add(2, 1)], 3).unwrap();
        assert!(Products::new(&sum, QuadraticClaim, Some(Q::ONE)).is_none());
    }
}
