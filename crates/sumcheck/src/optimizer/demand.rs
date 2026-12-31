//! Coefficient support and backward demand for one fixed circuit.

use alloc::{vec, vec::Vec};
use core::ops::Range;
use kyet_field::{Field, Quadratic128 as Q};

use crate::{Circuit, Gate, RoundPolynomial};

/// Dense indices in the checked workspace of the original circuit.
fn row(c: &Circuit<Q>, id: usize) -> Range<usize> {
    c.offsets()[id]..c.offsets()[id + 1]
}

/// Returns powers that may be nonzero, independently of the input tables.
/// Addition uses a conservative union unless cancellation is structural.
fn support(c: &Circuit<Q>) -> Vec<bool> {
    use Gate::*;
    let mut present = vec![false; c.offsets()[c.output() + 1]];
    // Temporarily use the first slot of each row as a reachability bit.
    // Even an unused branch can contain a large dense convolution.
    let sparse = c.has_unused_gates();
    if sparse {
        present[c.offsets()[c.output()]] = true;
        for id in (0..=c.output()).rev() {
            if present[c.offsets()[id]]
                && let Add(a, b) | Mul(a, b) = c.gates()[id]
            {
                present[c.offsets()[a]] = true;
                present[c.offsets()[b]] = true;
            }
        }
    }
    for id in 0..=c.output() {
        if sparse && !core::mem::take(&mut present[c.offsets()[id]]) {
            continue;
        }
        let (before, tail) = present.split_at_mut(c.offsets()[id]);
        let out = &mut tail[..=c.degrees()[id]];
        let read = |child| &before[row(c, child)];
        match c.gates()[id] {
            Input(_) => out.fill(true),
            Constant(x) => out[0] = !x.is_zero(),
            Add(a, b) if c.gates()[a] == c.gates()[b] => {}
            Add(a, b) => {
                for child in [a, b] {
                    for (dst, &src) in out.iter_mut().zip(read(child)) {
                        *dst |= src;
                    }
                }
            }
            // Frobenius fixes the support even when the evaluator uses
            // schoolbook convolution for the surviving coefficients.
            Mul(a, b) if c.gates()[a] == c.gates()[b] => {
                for (i, &src) in read(a).iter().enumerate() {
                    out[2 * i] = src;
                }
            }
            Mul(a, b) => {
                for (i, &left) in read(a).iter().enumerate() {
                    if left {
                        for (dst, &right) in out[i..].iter_mut().zip(read(b)) {
                            *dst |= right;
                        }
                    }
                }
            }
        }
    }
    present
}

/// Marks every source of a demanded power, counting products as we go.
/// Reverse topological order finishes all consumers before visiting a child.
fn dependencies(
    c: &Circuit<Q>,
    present: &[bool],
    simplify: bool,
    omit_linear: bool,
) -> (Vec<bool>, usize) {
    use Gate::*;
    let mut needed = vec![false; present.len()];
    for (k, slot) in row(c, c.output()).enumerate() {
        needed[slot] = present[slot] && !(omit_linear && k == 1);
    }
    let mut products = 0;
    for id in (0..=c.output()).rev() {
        let (before, tail) = needed.split_at_mut(c.offsets()[id]);
        let out = &tail[..=c.degrees()[id]];
        if !out.contains(&true) {
            continue;
        }
        match c.gates()[id] {
            Input(_) | Constant(_) => {}
            Add(a, b) => {
                for child in [a, b] {
                    for (k, slot) in row(c, child).enumerate() {
                        before[slot] |= out[k] && present[slot];
                    }
                }
            }
            Mul(a, b) if simplify && a == b => {
                for (i, slot) in row(c, a).enumerate() {
                    if out[2 * i] {
                        before[slot] = true;
                        products += 1;
                    }
                }
            }
            Mul(a, b) => {
                for (i, left) in row(c, a).enumerate() {
                    if !present[left] {
                        continue;
                    }
                    for (j, right) in row(c, b).enumerate() {
                        if out[i + j] && present[right] {
                            before[left] = true;
                            before[right] = true;
                            products += 1;
                        }
                    }
                }
            }
        }
    }
    (needed, products)
}

/// Stores a compact list of demanded powers per gate and its inverse.
/// The circuit limits each power to 1,024 and all slots to 2²⁰.
/// No convolution pairs are stored, even for a dense high-degree product.
#[derive(Clone, Debug)]
pub(super) struct Demand {
    order: Vec<usize>,
    starts: Vec<usize>,
    powers: Vec<u16>,
    slots: Vec<u32>,
    products: usize,
    simplify: bool,
    omit_linear: bool,
}

impl Demand {
    /// Builds the first and optional later-round plans from one support pass.
    /// Only later rounds can rely on a previously established aggregate claim.
    pub(super) fn plans(c: &Circuit<Q>, simplify: bool, later: bool) -> (Self, Option<Self>) {
        let present = support(c);
        let first = Self::compile(c, &present, simplify, false);
        // A structurally absent linear term needs no reconstruction
        // or tracked running claim. Reuse the full plan in later rounds.
        let root = &present[row(c, c.output())];
        let later = (later && root.get(1) == Some(&true))
            .then(|| Self::compile(c, &present, simplify, true));
        (first, later)
    }

    /// Compiles a reusable plan using space linear in the checked widths.
    fn compile(c: &Circuit<Q>, present: &[bool], simplify: bool, omit_linear: bool) -> Self {
        let (needed, products) = dependencies(c, present, simplify, omit_linear);
        let mut order = Vec::new();
        let mut starts = Vec::with_capacity(c.output() + 2);
        let mut powers = Vec::with_capacity(1 + needed.iter().filter(|&&x| x).count());
        let mut slots = vec![0; needed.len()];
        // Slot zero stays zero. Missing powers in either summand read it.
        powers.push(0);
        for id in 0..=c.output() {
            let start = powers.len();
            starts.push(start);
            for (k, slot) in row(c, id).enumerate() {
                if needed[slot] {
                    slots[slot] = powers.len() as u32;
                    powers.push(k as u16);
                }
            }
            if powers.len() != start {
                order.push(id);
            }
        }
        starts.push(powers.len());
        Self {
            order,
            starts,
            powers,
            slots,
            products,
            simplify,
            omit_linear,
        }
    }

    /// Returns field products per suffix, counting each square once.
    pub(super) fn products(&self) -> usize {
        self.products
    }

    /// Returns coefficient scratch slots including the shared zero slot.
    /// The dense round accumulator requires another degree bound plus one.
    pub(super) fn slots(&self) -> usize {
        self.powers.len()
    }

    /// Returns the packed indices assigned to this gate.
    fn range(&self, id: usize) -> Range<usize> {
        self.starts[id]..self.starts[id + 1]
    }

    /// Sums one message from raw endpoint pairs, with two allocations per round.
    /// A plan omitting the root linear term requires a trusted aggregate claim.
    pub(super) fn round(
        &self,
        c: &Circuit<Q>,
        pairs: usize,
        mut get: impl FnMut(usize, usize) -> (Q, Q),
        claim: Option<Q>,
    ) -> RoundPolynomial<Q> {
        use Gate::*;
        let mut values = vec![Q::ZERO; self.slots()];
        let mut sum = vec![Q::ZERO; c.degree_bound() + 1];
        let slots = |id| &self.slots[row(c, id)];
        for pair in 0..pairs {
            for &id in &self.order {
                let dest = self.range(id);
                match c.gates()[id] {
                    Input(input) => {
                        let (a, b) = get(input, pair);
                        for dst in dest {
                            values[dst] = if self.powers[dst] == 0 { a } else { b - a };
                        }
                    }
                    Constant(x) => values[dest.start] = x,
                    Add(a, b) => {
                        let left = slots(a);
                        let right = slots(b);
                        for dst in dest {
                            let k = self.powers[dst] as usize;
                            let i = left.get(k).copied().unwrap_or(0);
                            let j = right.get(k).copied().unwrap_or(0);
                            values[dst] = values[i as usize] + values[j as usize];
                        }
                    }
                    Mul(a, b) if self.simplify && a == b => {
                        let src = slots(a);
                        for dst in dest {
                            let k = self.powers[dst] as usize;
                            values[dst] = values[src[k / 2] as usize].square();
                        }
                    }
                    Mul(a, b) => {
                        values[dest].fill(Q::ZERO);
                        let out = slots(id);
                        for i in self.range(a) {
                            for j in self.range(b) {
                                let k = self.powers[i] as usize + self.powers[j] as usize;
                                let dst = out[k] as usize;
                                if dst != 0 {
                                    let term = values[i] * values[j];
                                    values[dst] += term;
                                }
                            }
                        }
                    }
                }
            }
            for i in self.range(c.output()) {
                sum[self.powers[i] as usize] += values[i];
            }
        }
        // Only the aggregate polynomial obeys the supplied endpoint sum.
        if self.omit_linear && sum.len() > 1 {
            let claim = claim.expect("omitted coefficient requires a running claim");
            sum[1] = sum[2..].iter().fold(claim, |s, &x| s + x);
        }
        RoundPolynomial::from_coefficients(sum)
    }
}

#[cfg(test)]
#[path = "demand_tests.rs"]
mod tests;
