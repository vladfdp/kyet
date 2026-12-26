use alloc::{vec, vec::Vec};
use kyet_field::BinaryField;

use crate::{Circuit, Gate, RoundPolynomial};

/// Full coefficient convolution, independent of any claimed sum.
pub(crate) struct Round<'a, F> {
    circuit: &'a Circuit<F>,
    scratch: Vec<F>,
    sum: Vec<F>,
    squares: bool,
}

impl<'a, F: BinaryField> Round<'a, F> {
    pub(crate) fn new(circuit: &'a Circuit<F>) -> Self {
        Self {
            circuit,
            squares: false,
            scratch: vec![F::ZERO; circuit.offsets()[circuit.gates().len()]],
            sum: vec![F::ZERO; circuit.degree_bound() + 1],
        }
    }

    pub(crate) fn with_squares(circuit: &'a Circuit<F>) -> Self {
        Self {
            squares: true,
            ..Self::new(circuit)
        }
    }

    /// Adds the contribution of one Boolean suffix from its input endpoints.
    pub(crate) fn push(&mut self, pairs: &[(F, F)]) {
        let c = self.circuit;
        let offsets = c.offsets();
        for (id, gate) in c.gates().iter().copied().enumerate() {
            if self.squares
                && let Gate::Mul(a, b) = gate
                && a == b
            {
                crate::kernels::square::write(
                    &mut self.scratch,
                    offsets[a],
                    offsets[id],
                    c.degrees()[a],
                );
                continue;
            }
            let (earlier, rest) = self.scratch.split_at_mut(offsets[id]);
            let dest = &mut rest[..=c.degrees()[id]];
            let read = |i: usize| &earlier[offsets[i]..offsets[i + 1]];
            match gate {
                Gate::Input(i) => {
                    let (a, b) = pairs[i];
                    dest.copy_from_slice(&[a, b - a]);
                }
                Gate::Constant(x) => dest[0] = x,
                Gate::Add(a, b) => {
                    let left = read(a);
                    dest[..left.len()].copy_from_slice(left);
                    dest[left.len()..].fill(F::ZERO);
                    for (slot, &coefficient) in dest.iter_mut().zip(read(b)) {
                        *slot += coefficient;
                    }
                }
                Gate::Mul(a, b) => {
                    dest.fill(F::ZERO);
                    for (i, &x) in read(a).iter().enumerate() {
                        for (slot, &y) in dest[i..].iter_mut().zip(read(b)) {
                            *slot += x * y;
                        }
                    }
                }
            }
        }
        let start = offsets[c.output()];
        for (slot, &x) in self.sum.iter_mut().zip(&self.scratch[start..]) {
            *slot += x;
        }
    }

    #[cfg(feature = "parallel")]
    pub(crate) fn merge(&mut self, other: Self) {
        for (sum, part) in self.sum.iter_mut().zip(other.sum) {
            *sum += part;
        }
    }

    pub(crate) fn finish(self) -> RoundPolynomial<F> {
        RoundPolynomial::from_coefficients(self.sum)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyet_field::{Field, Tower2 as F};
    use kyet_polynomial::UnivariatePoly;

    const Z: F = F::ZERO;
    const O: F = F::ONE;

    #[test]
    fn zero_sum_can_bind_to_a_nonzero_claim() {
        // A = x₀, B = x₁. AB + A²B vanishes at every vertex.
        let circuit = Circuit::from_products(2, &[(O, &[0, 1]), (O, &[0, 0, 1])]).unwrap();
        let mut first = Round::new(&circuit);
        first.push(&[(Z, O), (Z, Z)]);
        first.push(&[(Z, O), (O, O)]);
        let g = first.finish();
        assert_eq!(g.coefficients(), &[Z, O, O]);
        assert_eq!(g.evaluate(Z) + g.evaluate(O), Z);

        let t = F::from_bits(2).unwrap();
        assert_eq!(t.square() + t, O);
        assert_eq!(g.evaluate(t), O);
        let mut second = Round::new(&circuit);
        second.push(&[(t, t), (Z, O)]);
        assert_eq!(second.finish().coefficients(), &[Z, O]);
    }

    #[test]
    fn cubic_and_constant_terms_share_a_shorter_input() {
        use Gate::*;
        let circuit = Circuit::new(
            1,
            vec![
                Constant(O),
                Input(0),
                Mul(1, 1),
                Mul(2, 1),
                Add(0, 3),
                Mul(3, 3),
            ],
            4,
        )
        .unwrap();
        let mut round = Round::new(&circuit);
        round.push(&[(Z, O)]);
        assert_eq!(round.finish().coefficients(), &[O, Z, Z, O]);
        let mut round = Round::new(&circuit);
        round.push(&[(Z, O)]);
        round.push(&[(O, O)]);
        round.push(&[(Z, O)]);
        assert!(round.finish().coefficients().is_empty());
    }
}
