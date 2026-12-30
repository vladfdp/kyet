//! Product shortcuts apply only to the whole output, never a subexpression.

use alloc::{vec, vec::Vec};
use kyet_field::{Binary64, ExtensionField, Field, Quadratic128 as Q};
use kyet_polynomial::UnivariateEvaluationPolynomial;

use crate::{Circuit, Gate, ProductKernel, RoundPolynomial};

fn input(circuit: &Circuit<Q>, id: usize) -> Option<usize> {
    if let Gate::Input(i) = circuit.gates()[id] {
        Some(i)
    } else {
        None
    }
}

pub(crate) fn product(circuit: &Circuit<Q>, id: usize) -> Option<[usize; 2]> {
    let Gate::Mul(a, b) = circuit.gates()[id] else {
        return None;
    };
    Some([input(circuit, a)?, input(circuit, b)?])
}

pub(crate) fn triple(circuit: &Circuit<Q>) -> Option<[usize; 3]> {
    triple_at(circuit, circuit.output())
}

pub(crate) fn triple_at(circuit: &Circuit<Q>, id: usize) -> Option<[usize; 3]> {
    let Gate::Mul(a, b) = circuit.gates()[id] else {
        return None;
    };
    let factors = |ab, c| {
        let [i, j] = product(circuit, ab)?;
        Some([i, j, input(circuit, c)?])
    };
    factors(a, b).or_else(|| factors(b, a))
}

/// Identify direct products before enabling pending-claim tracking.
pub(super) fn direct(circuit: &Circuit<Q>) -> ProductKernel {
    if product(circuit, circuit.output()).is_some() {
        ProductKernel::QuadraticClaim
    } else if triple(circuit).is_some() {
        ProductKernel::CubicClaim
    } else {
        ProductKernel::Schoolbook
    }
}

pub(crate) struct Products<'a>(Kernel<'a>);

enum Kernel<'a> {
    Two(Quadratic),
    Three(Cubic),
    Higher(Interpolation<'a>),
}

impl<'a> Products<'a> {
    pub(crate) fn new(
        circuit: &'a Circuit<Q>,
        method: ProductKernel,
        claim: Option<Q>,
    ) -> Option<Self> {
        use ProductKernel::*;
        Some(Self(match method {
            QuadraticThree | QuadraticClaim => Kernel::Two(Quadratic::new(circuit, method, claim)?),
            CubicClaim | CubicAlpha => {
                Kernel::Three(Cubic::new(circuit, claim?, method == CubicAlpha)?)
            }
            Interpolate => Kernel::Higher(Interpolation::new(circuit)?),
            Schoolbook => return None,
        }))
    }

    pub(crate) fn push(&mut self, pairs: &[(Q, Q)]) {
        match &mut self.0 {
            Kernel::Two(k) => k.push(pairs),
            Kernel::Three(k) => k.push(pairs),
            Kernel::Higher(k) => k.push(pairs),
        }
    }

    #[cfg(feature = "parallel")]
    pub(crate) fn merge(&mut self, other: Self) {
        match (&mut self.0, other.0) {
            (Kernel::Two(a), Kernel::Two(b)) => {
                a.at_zero += b.at_zero;
                a.at_one += b.at_one;
                a.leading += b.leading;
            }
            (Kernel::Three(a), Kernel::Three(b)) => {
                a.at_zero += b.at_zero;
                a.middle += b.middle;
                a.leading += b.leading;
            }
            (Kernel::Higher(a), Kernel::Higher(b)) => {
                for (sum, part) in a.values.iter_mut().zip(b.values) {
                    *sum += part;
                }
            }
            _ => unreachable!("all workers use the same product kernel"),
        }
    }

    pub(crate) fn finish(self) -> RoundPolynomial<Q> {
        match self.0 {
            Kernel::Two(k) => k.finish(),
            Kernel::Three(k) => k.finish(),
            Kernel::Higher(k) => k.finish(),
        }
    }
}

struct Quadratic {
    factors: [usize; 2],
    claim: Option<Q>,
    at_zero: Q,
    at_one: Q,
    leading: Q,
}

impl Quadratic {
    fn new(circuit: &Circuit<Q>, method: ProductKernel, claim: Option<Q>) -> Option<Self> {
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

    fn push(&mut self, pairs: &[(Q, Q)]) {
        let [i, j] = self.factors;
        let (a, a1) = pairs[i];
        let (b, b1) = pairs[j];
        self.at_zero += a * b;
        self.leading += (a + a1) * (b + b1);
        if self.claim.is_none() {
            self.at_one += a1 * b1;
        }
    }

    fn finish(self) -> RoundPolynomial<Q> {
        let sum = self.claim.unwrap_or(self.at_zero + self.at_one);
        RoundPolynomial::from_coefficients(vec![self.at_zero, sum + self.leading, self.leading])
    }
}

// The polynomial-basis generator is neither zero nor one. Scaling by it
// costs one base multiplication per coordinate of a quadratic element.
const ALPHA: Binary64 = Binary64::from_bits(2).unwrap();

struct Cubic {
    factors: [usize; 3],
    claim: Q,
    at_alpha: bool,
    at_zero: Q,
    middle: Q,
    leading: Q,
}

impl Cubic {
    fn new(circuit: &Circuit<Q>, claim: Q, at_alpha: bool) -> Option<Self> {
        Some(Self {
            factors: triple(circuit)?,
            claim,
            at_alpha,
            at_zero: Q::ZERO,
            middle: Q::ZERO,
            leading: Q::ZERO,
        })
    }

    fn push(&mut self, pairs: &[(Q, Q)]) {
        let [i, j, k] = self.factors;
        let (a, a1) = pairs[i];
        let (b, b1) = pairs[j];
        let (c, c1) = pairs[k];
        let (u, v, w) = (a + a1, b + b1, c + c1);
        let p0 = a * b;
        let p2 = u * v;
        self.at_zero += p0 * c;
        self.leading += p2 * w;
        self.middle += if self.at_alpha {
            (a + u.mul_base(ALPHA)) * (b + v.mul_base(ALPHA)) * (c + w.mul_base(ALPHA))
        } else {
            // Recover the inner product's linear term locally from its endpoints.
            let p1 = a1 * b1 + p0 + p2;
            p2 * c + p1 * w
        };
    }

    fn finish(self) -> RoundPolynomial<Q> {
        let s = self.claim + self.leading;
        let quadratic = if self.at_alpha {
            // s = c1 + c2. Eliminating c1 leaves (α² + α)c2.
            let a2 = ALPHA.square();
            let numerator =
                self.middle + self.at_zero + s.mul_base(ALPHA) + self.leading.mul_base(a2 * ALPHA);
            numerator.mul_base((a2 + ALPHA).try_inverse().expect("α differs from 0 and 1"))
        } else {
            self.middle
        };
        RoundPolynomial::from_coefficients(vec![
            self.at_zero,
            s + quadratic,
            quadratic,
            self.leading,
        ])
    }
}

/// Accumulate d+1 point values, then use Newton interpolation once per round.
struct Interpolation<'a> {
    circuit: &'a Circuit<Q>,
    points: Vec<Q>,
    values: Vec<Q>,
    inputs: Vec<Q>,
    gates: Vec<Q>,
}

impl<'a> Interpolation<'a> {
    fn new(circuit: &'a Circuit<Q>) -> Option<Self> {
        let degree = circuit.degree_bound();
        if !(4..=16).contains(&degree) {
            return None;
        }
        let points = (0..=degree)
            .map(|i| Q::embed(Binary64::from_bits(i as u64).unwrap()))
            .collect();
        Some(Self {
            circuit,
            points,
            values: vec![Q::ZERO; degree + 1],
            inputs: vec![Q::ZERO; circuit.input_count()],
            gates: vec![Q::ZERO; circuit.gates().len()],
        })
    }

    fn push(&mut self, pairs: &[(Q, Q)]) {
        for (&x, y) in self.points.iter().zip(&mut self.values) {
            for (slot, &(a, b)) in self.inputs.iter_mut().zip(pairs) {
                *slot = a + x * (b - a);
            }
            *y += self.circuit.evaluate_into(&self.inputs, &mut self.gates);
        }
    }

    fn finish(self) -> RoundPolynomial<Q> {
        UnivariateEvaluationPolynomial::from_evaluations(self.points, self.values)
            .expect("distinct polynomial-basis words")
            .into_coefficients()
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

    #[test]
    fn cubic_all_affine_triples_and_seeded_rounds() {
        let c = Circuit::new(
            3,
            vec![Input(1), Input(2), Input(0), Mul(2, 0), Mul(1, 3)],
            4,
        )
        .unwrap();
        small_fields::<3>(&c, &[CubicClaim, CubicAlpha]);
        for method in [CubicClaim, CubicAlpha] {
            assert!(Products::new(&c, method, None).is_none());
            let scaled = Circuit::new(
                2,
                vec![Input(0), Input(1), Constant(Q::ONE), Mul(0, 1), Mul(3, 2)],
                4,
            )
            .unwrap();
            assert!(Products::new(&scaled, method, Some(Q::ONE)).is_none());
        }
        let y = Q::new(Binary64::ZERO, Binary64::ONE);
        let rows = [
            [(y, Q::ONE), (Q::ZERO, y), (Q::ONE, y + Q::ONE)],
            [(Q::ONE, Q::ZERO), (y, y), (y + Q::ONE, y)],
        ];
        check(&c, &rows, &[CubicClaim, CubicAlpha]);
    }

    #[test]
    fn interpolate_bounded_high_degree_and_cancellation() {
        let y = Q::new(Binary64::ZERO, Binary64::ONE);
        let row = [(y, Q::ONE), (Q::ONE, y + Q::ONE), (y, y), (Q::ZERO, y)];
        let quartic = Circuit::from_products(4, &[(Q::ONE, &[1, 2, 3, 0])]).unwrap();
        check(&quartic, &[row], &[Interpolate]);
        check(&quartic, &[row, row], &[Interpolate]);

        let mut gates = vec![Input(0)];
        gates.extend((0..4).map(|i| Mul(i, i)));
        let sixteenth = Circuit::new(1, gates.clone(), 4).unwrap();
        let mut kernel = Products::new(&sixteenth, Interpolate, None).unwrap();
        kernel.push(&[(y, Q::ONE)]);
        let mut expected = vec![Q::ZERO; 17];
        expected[0] = y.pow(16);
        expected[16] = (Q::ONE + y).pow(16);
        assert_eq!(kernel.finish().coefficients(), expected);

        gates.push(Mul(4, 0));
        let seventeen = Circuit::new(1, gates, 5).unwrap();
        assert!(Products::new(&seventeen, Interpolate, None).is_none());
    }
}
