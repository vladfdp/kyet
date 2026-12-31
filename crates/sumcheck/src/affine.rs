//! Constant wrappers around an entire product, independent of input order.

use crate::{Circuit, Gate, RoundPolynomial};
use alloc::vec;
use kyet_field::{Field, Quadratic128 as Q};

/// An identity of the form output = scale × gate[id] + offset.
#[derive(Clone, Copy)]
pub(crate) struct Affine {
    pub(crate) id: usize,
    pub(crate) scale: Q,
    pub(crate) offset: Q,
}

impl Affine {
    /// Walks only the outer chain of literal constants. A subexpression
    /// inside the product must still satisfy the ordinary factor checks.
    pub(crate) fn peel(circuit: &Circuit<Q>) -> Self {
        use Gate::*;
        let gates = circuit.gates();
        let mut id = circuit.output();
        let mut scale = Q::ONE;
        let mut offset = Q::ZERO;
        while let gate @ (Add(i, j) | Mul(i, j)) = gates[id] {
            let (constant, next) = match (gates[i], gates[j]) {
                (Constant(c), _) => (c, j),
                (_, Constant(c)) => (c, i),
                _ => break,
            };
            // Composing from the output inward scales each inner offset
            // by precisely the outer multipliers seen so far.
            if matches!(gate, Add(_, _)) {
                offset += scale * constant;
            } else {
                scale *= constant;
            }
            id = next;
        }
        Self { id, scale, offset }
    }

    pub(crate) fn scaled(self, x: Q) -> Q {
        if self.scale.is_one() {
            x
        } else {
            self.scale * x
        }
    }

    /// Finalize once after all suffix ranges merge. The endpoint sum
    /// belongs to the scaled product already. Never invert the multiplier.
    pub(super) fn round(
        self,
        [zero, one, middle, top]: [Q; 4],
        sum: Option<Q>,
        cubic: bool,
    ) -> RoundPolynomial<Q> {
        let c0 = self.scaled(zero) + self.offset;
        let s = sum.unwrap_or_else(|| self.scaled(zero + one));
        let leading = self.scaled(top);
        let coefficients = if cubic {
            let c2 = self.scaled(middle);
            vec![c0, s + c2 + leading, c2, leading]
        } else {
            vec![c0, s + leading, leading]
        };
        RoundPolynomial::from_coefficients(coefficients)
    }
}
