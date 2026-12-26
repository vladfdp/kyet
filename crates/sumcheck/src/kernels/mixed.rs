//! Native first-message arithmetic. Each gate keeps the smallest declared
//! field containing both operands. Only the root must enter the common sum.

use alloc::{vec, vec::Vec};
use core::{convert::identity, ops::Mul};

use kyet_field::{Binary64 as B, ExtensionField, F2, Field, Quadratic128 as Q};

use crate::{Circuit, Gate, RoundPolynomial, Table};

enum Poly {
    Bit(Vec<F2>),
    Base(Vec<B>),
    Extension(Vec<Q>),
}

fn select<F: Field>(bit: F2, value: F) -> F {
    if bool::from(bit) { value } else { F::ZERO }
}

fn lift_bit<F: Field>(bit: F2) -> F {
    select(bit, F::ONE)
}

impl Poly {
    /// Allocates each gate's native buffer once, following the topological order.
    fn plan(circuit: &Circuit<Q>, tables: &[Table<'_>]) -> Vec<Self> {
        use Poly::*;
        let mut buffers = Vec::with_capacity(circuit.gates().len());
        for (&gate, &degree) in circuit.gates().iter().zip(circuit.degrees()) {
            let width = degree + 1;
            let buffer = match gate {
                Gate::Input(i) => match tables[i] {
                    Table::Bit(_) => Bit(vec![F2::ZERO; 2]),
                    Table::Base(_) => Base(vec![B::ZERO; 2]),
                    Table::Extension(_) => Extension(vec![Q::ZERO; 2]),
                },
                Gate::Constant(x) if x.is_zero() || x.is_one() => Bit(vec![F2::from(x.is_one())]),
                Gate::Constant(x) => match x.into_components() {
                    (a, b) if b.is_zero() => Base(vec![a]),
                    _ => Extension(vec![x]),
                },
                Gate::Mul(a, b) | Gate::Add(a, b) => match (&buffers[a], &buffers[b]) {
                    (Extension(_), _) | (_, Extension(_)) => Extension(vec![Q::ZERO; width]),
                    (Base(_), _) | (_, Base(_)) => Base(vec![B::ZERO; width]),
                    (Bit(_), Bit(_)) => Bit(vec![F2::ZERO; width]),
                },
            };
            buffers.push(buffer);
        }
        buffers
    }

    fn load(&mut self, table: Table<'_>, i: usize) {
        fn affine<F: Field>(out: &mut [F], values: &[F], i: usize) {
            out.copy_from_slice(&[values[i], values[i + 1] - values[i]]);
        }
        match (self, table) {
            (Self::Bit(out), Table::Bit(t)) => affine(out, t.evaluations(), i),
            (Self::Base(out), Table::Base(t)) => affine(out, t.evaluations(), i),
            (Self::Extension(out), Table::Extension(t)) => affine(out, t.evaluations(), i),
            _ => unreachable!("input buffers inherit the table field"),
        }
    }

    fn apply(&mut self, a: &Self, b: &Self, product: bool) {
        use Poly::*;
        // Both operations commute, so put the narrower operand first.
        match (self, a, b) {
            (Bit(out), Bit(x), Bit(y)) => combine(out, x, y, product, identity, select),
            (Base(out), Base(x), Base(y)) => combine(out, x, y, product, identity, Mul::mul),
            (Extension(out), Extension(x), Extension(y)) => {
                combine(out, x, y, product, identity, Mul::mul)
            }
            (Base(out), Bit(x), Base(y)) | (Base(out), Base(y), Bit(x)) => {
                combine(out, x, y, product, lift_bit, select)
            }
            (Extension(out), Bit(x), Extension(y)) | (Extension(out), Extension(y), Bit(x)) => {
                combine(out, x, y, product, lift_bit, select)
            }
            (Extension(out), Base(x), Extension(y)) | (Extension(out), Extension(y), Base(x)) => {
                combine(out, x, y, product, Q::embed, |a, b| b.mul_base(a))
            }
            _ => unreachable!("gate buffers use the larger operand field"),
        }
    }

    fn accumulate(&self, sum: &mut [Q]) {
        fn add<F: Field>(out: &mut [Q], values: &[F], lift: impl Fn(F) -> Q) {
            for (dest, &value) in out.iter_mut().zip(values) {
                *dest += lift(value);
            }
        }
        match self {
            Self::Bit(values) => add(sum, values, lift_bit),
            Self::Base(values) => add(sum, values, Q::embed),
            Self::Extension(values) => add(sum, values, identity),
        }
    }
}

/// Adds or convolves in the wider field, promoting only at the arithmetic boundary.
fn combine<F: Field, G: Field>(
    out: &mut [G],
    x: &[F],
    y: &[G],
    product: bool,
    lift: impl Fn(F) -> G,
    multiply: impl Fn(F, G) -> G,
) {
    out.fill(G::ZERO);
    if product {
        for (i, &a) in x.iter().enumerate() {
            for (slot, &b) in out[i..].iter_mut().zip(y) {
                *slot += multiply(a, b);
            }
        }
    } else {
        out[..y.len()].copy_from_slice(y);
        for (slot, &a) in out.iter_mut().zip(x) {
            *slot += lift(a);
        }
    }
}

/// Builds the full first message directly from native column pairs.
pub(crate) fn compute(
    circuit: &Circuit<Q>,
    tables: &[Table<'_>],
    entries: usize,
) -> RoundPolynomial<Q> {
    if tables.is_empty() && entries > 2 {
        return RoundPolynomial::zero();
    }
    RoundPolynomial::from_coefficients(compute_range(circuit, tables, 0..entries))
}

/// Returns untrimmed coefficients for an even-aligned range of input pairs.
pub(crate) fn compute_range(
    circuit: &Circuit<Q>,
    tables: &[Table<'_>],
    entries: core::ops::Range<usize>,
) -> Vec<Q> {
    let mut buffers = Poly::plan(circuit, tables);
    let mut sum = vec![Q::ZERO; circuit.degree_bound() + 1];
    for i in entries.step_by(2) {
        for (id, &gate) in circuit.gates().iter().enumerate() {
            let (prior, rest) = buffers.split_at_mut(id);
            let dest = &mut rest[0];
            match gate {
                Gate::Input(k) => dest.load(tables[k], i),
                Gate::Constant(_) => {}
                Gate::Add(a, b) => dest.apply(&prior[a], &prior[b], false),
                Gate::Mul(a, b) => dest.apply(&prior[a], &prior[b], true),
            }
        }
        buffers[circuit.output()].accumulate(&mut sum);
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::round::Round;
    use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;

    fn expected(circuit: &Circuit<Q>, tables: &[Table<'_>], entries: usize) -> RoundPolynomial<Q> {
        let mut round = Round::new(circuit);
        for i in (0..entries).step_by(2) {
            let pairs: Vec<_> = tables
                .iter()
                .map(|t| (t.value(i), t.value(i + 1)))
                .collect();
            round.push(&pairs);
        }
        round.finish()
    }

    #[test]
    fn all_selectors_and_permutations_preserve_promotions() {
        use Gate::*;
        let b = |v| B::from_bits(v).unwrap();
        let high = b(1 << 63);
        let y = Q::new(b(2), high);
        let base = Mle::from_evaluations(vec![B::ZERO, high, B::ONE, b(3)]).unwrap();
        let ext = Mle::from_evaluations(vec![y, Q::ONE, y.square(), Q::ZERO]).unwrap();
        let gates = vec![
            Input(0),
            Input(1),
            Input(2),
            Mul(0, 1),
            Mul(3, 2),
            Add(0, 1),
            Add(5, 2),
            Mul(6, 6),
            Add(4, 7),
            Constant(y),
            Mul(9, 0),
            Add(8, 10),
            Constant(Q::embed(b(5))),
            Add(0, 12),
            Mul(13, 1),
            Add(11, 14),
            Constant(Q::ONE),
            Add(16, 0),
            Mul(0, 0),
            Mul(18, 18),
            Add(19, 17),
            Add(20, 15),
        ];
        for mask in 0..16 {
            let bits =
                Mle::from_evaluations((0..4).map(|i| F2::from(mask & (1 << i) != 0)).collect())
                    .unwrap();
            let columns = [
                Table::Bit(&bits),
                Table::Base(&base),
                Table::Extension(&ext),
            ];
            for order in [
                [0, 1, 2],
                [0, 2, 1],
                [1, 0, 2],
                [1, 2, 0],
                [2, 0, 1],
                [2, 1, 0],
            ] {
                let tables = order.map(|i| columns[i]);
                for root in [3, 4, 5, 17, 18, 20, 21] {
                    let circuit = Circuit::new(3, gates.clone(), root).unwrap();
                    assert_eq!(
                        compute(&circuit, &tables, 4),
                        expected(&circuit, &tables, 4)
                    );
                }
            }
        }
    }

    #[test]
    fn shared_high_bit_vector_and_constant_tails() {
        let high = B::from_bits(1 << 63).unwrap();
        let b = |x| B::from_bits(x).unwrap();
        let base = Mle::from_evaluations(vec![b(0), high, b(1), b(3)]).unwrap();
        let bits = Mle::from_evaluations(vec![F2::ZERO, F2::ONE, F2::ONE, F2::ZERO]).unwrap();
        let circuit = Circuit::from_products(2, &[(Q::ONE, &[0, 1]), (Q::ONE, &[1])]).unwrap();
        let message = compute(&circuit, &[Table::Base(&base), Table::Bit(&bits)], 4);
        assert_eq!(
            message.coefficients(),
            &[Q::ZERO, Q::embed(b(3)), Q::embed(high + b(2))]
        );
        let constant = Circuit::new(0, vec![Gate::Constant(Q::ONE)], 0).unwrap();
        for n in [2, 4, 8] {
            assert_eq!(compute(&constant, &[], n), expected(&constant, &[], n));
        }
    }
}
