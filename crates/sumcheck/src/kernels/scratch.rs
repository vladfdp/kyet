//! Last-use storage planned once per message.

use alloc::{vec, vec::Vec};
use kyet_field::{Field, Quadratic128 as Q};

use crate::{Circuit, Gate, RoundPolynomial};

const NONE: usize = usize::MAX;

#[derive(Clone, Copy)]
struct Slot {
    start: usize,
    linear: bool,
}

pub(crate) struct Scheduled<'a> {
    circuit: &'a Circuit<Q>,
    order: Vec<usize>,
    slots: Vec<Slot>,
    scratch: Vec<Q>,
    sum: Vec<Q>,
    squares: bool,
    claim: Option<Q>,
}

/// Iterative depth-first postorder avoids recursion on deep chains of additions.
/// Each finished node is marked before its parent checks the next child.
fn schedule(c: &Circuit<Q>, slots: &mut [Slot], stack: &mut [usize]) -> Vec<usize> {
    let mut order = Vec::with_capacity(slots.len());
    stack[0] = c.output();
    let mut depth = 1;
    while depth != 0 {
        let id = stack[depth - 1];
        if let Gate::Add(a, b) | Gate::Mul(a, b) = c.gates()[id]
            && let Some(next) = [a, b].into_iter().find(|&i| slots[i].start == NONE)
        {
            stack[depth] = next;
            depth += 1;
            continue;
        }
        slots[id].start = 0;
        order.push(id);
        depth -= 1;
    }
    order
}

/// Counts reads and takes the union of coefficient demands at shared gates.
/// Only index one can be omitted. For products it contributes to index two
/// when multiplied by a positive-degree sibling's linear coefficient.
fn demands(c: &Circuit<Q>, order: &[usize], slots: &mut [Slot], uses: &mut [usize]) {
    for &id in order.iter().rev() {
        let gate = c.gates()[id];
        if let Gate::Add(a, b) | Gate::Mul(a, b) = gate {
            for (child, sibling) in [(a, b), (b, a)] {
                uses[child] += 1;
                let cross = matches!(gate, Gate::Mul(..)) && c.degrees()[sibling] > 0;
                slots[child].linear |= slots[id].linear || cross;
            }
        }
    }
}

/// Assigns disjoint ranges to live gates. Retired gates link free ranges
/// by degree, reusing the now-dead read counts as next pointers.
fn allocate(
    c: &Circuit<Q>,
    order: &[usize],
    slots: &mut [Slot],
    uses: &mut [usize],
    free: &mut [usize],
) -> usize {
    let mut size = 0;
    for &id in order {
        let degree = c.degrees()[id];
        let previous = free[degree];
        if previous == NONE {
            slots[id].start = size;
            size += degree + 1;
        } else {
            slots[id].start = slots[previous].start;
            free[degree] = uses[previous];
        }

        // Even the final consumer must have space for its output before
        // releasing either operand. Repeated operands count as two reads.
        if let Gate::Add(a, b) | Gate::Mul(a, b) = c.gates()[id] {
            for child in [a, b] {
                uses[child] -= 1;
                if uses[child] == 0 {
                    let head = &mut free[c.degrees()[child]];
                    uses[child] = *head;
                    *head = child;
                }
            }
        }
    }
    size
}

impl<'a> Scheduled<'a> {
    pub(crate) fn new(circuit: &'a Circuit<Q>, claim: Option<Q>) -> Self {
        let n = circuit.gates().len();
        let width = circuit.degree_bound() + 1;
        let mut slots = vec![
            Slot {
                start: NONE,
                linear: false
            };
            n
        ];
        let mut work = vec![0; n + width];
        let order = schedule(circuit, &mut slots, &mut work[..n]);
        let (uses, free) = work.split_at_mut(n);
        uses.fill(0);
        free.fill(NONE);
        slots[circuit.output()].linear = claim.is_none();
        demands(circuit, &order, &mut slots, uses);
        let size = allocate(circuit, &order, &mut slots, uses, free);
        drop(work);

        Self {
            circuit,
            slots,
            order,
            scratch: vec![Q::ZERO; size],
            sum: vec![Q::ZERO; width],
            claim,
            squares: false,
        }
    }

    pub(crate) fn with_squares(circuit: &'a Circuit<Q>, claim: Option<Q>) -> Self {
        Self {
            squares: true,
            ..Self::new(circuit, claim)
        }
    }

    pub(crate) fn push(&mut self, pairs: &[(Q, Q)]) {
        let values = &mut self.scratch;
        let degrees = self.circuit.degrees();
        for &id in &self.order {
            let Slot { start, linear } = self.slots[id];
            match self.circuit.gates()[id] {
                Gate::Input(i) => {
                    let (a, b) = pairs[i];
                    values[start] = a;
                    values[start + 1] = if linear { b - a } else { Q::ZERO };
                }
                Gate::Constant(x) => values[start] = x,
                Gate::Add(a, b) => {
                    let left = self.slots[a].start;
                    let right = self.slots[b].start;
                    for k in 0..=degrees[id] {
                        values[start + k] = if !linear && k == 1 {
                            Q::ZERO
                        } else if k > degrees[a] {
                            values[right + k]
                        } else if k > degrees[b] {
                            values[left + k]
                        } else {
                            values[left + k] + values[right + k]
                        };
                    }
                }
                Gate::Mul(a, b) if self.squares && a == b => {
                    super::square::write(values, self.slots[a].start, start, degrees[a]);
                }
                Gate::Mul(a, b) => {
                    let left = self.slots[a].start;
                    let right = self.slots[b].start;
                    values[start..=start + degrees[id]].fill(Q::ZERO);
                    for i in 0..=degrees[a] {
                        for j in 0..=degrees[b] {
                            if linear || i + j != 1 {
                                let term = values[left + i] * values[right + j];
                                values[start + i + j] += term;
                            }
                        }
                    }
                }
            }
        }
        let start = self.slots[self.circuit.output()].start;
        for (sum, &x) in self.sum.iter_mut().zip(&values[start..]) {
            *sum += x;
        }
    }

    #[cfg(feature = "parallel")]
    pub(crate) fn merge(&mut self, other: Self) {
        for (sum, part) in self.sum.iter_mut().zip(other.sum) {
            *sum += part;
        }
    }

    pub(crate) fn finish(mut self) -> RoundPolynomial<Q> {
        // Only the aggregate root is constrained by the running claim.
        if self.sum.len() > 1
            && let Some(claim) = self.claim
        {
            self.sum[1] = self.sum[2..].iter().fold(claim, |s, &x| s + x);
        }
        RoundPolynomial::from_coefficients(self.sum)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Gate::*, round::Round};
    use kyet_field::Binary64 as B;
    use kyet_polynomial::UnivariatePoly;

    fn compare(c: &Circuit<Q>) {
        let mut full = Round::new(c);
        let mut scheduled = Scheduled::new(c, None);
        let scalar = |i: u64| Q::new(B::from_bits(i).unwrap(), B::from_bits(i * 3 + 1).unwrap());
        let rows: Vec<Vec<_>> = (0..5)
            .map(|r| {
                (0..c.input_count() as u64)
                    .map(|i| (scalar(7 * r + i), scalar(2 * r + 5 * i)))
                    .collect()
            })
            .collect();
        for pairs in &rows {
            full.push(pairs);
            scheduled.push(pairs);
        }
        let expected = full.finish();
        assert_eq!(scheduled.finish(), expected);
        let claim = expected.evaluate(Q::ZERO) + expected.evaluate(Q::ONE);
        let mut pruned = Scheduled::new(c, Some(claim));
        for pairs in &rows {
            pruned.push(pairs);
        }
        assert_eq!(pruned.finish(), expected);
    }

    #[test]
    fn union_of_demands_on_a_shared_gate() {
        // AB is needed directly (no linear term) and through ABC (all terms).
        let c = Circuit::new(
            3,
            vec![
                Input(0),
                Input(1),
                Input(2),
                Mul(0, 1),
                Mul(3, 2),
                Add(3, 4),
                Mul(4, 4),
            ],
            5,
        )
        .unwrap();
        let p = Scheduled::new(&c, Some(Q::ZERO));
        assert_eq!(p.order, [0, 1, 3, 2, 4, 5]);
        assert!(p.slots[3].linear);
        assert!(!p.slots[4].linear);
        assert_eq!(p.slots[6].start, NONE);
        assert_eq!(p.slots[2].start, p.slots[1].start);
        compare(&c);
    }

    #[test]
    fn repeated_operands_constants_and_mixed_widths() {
        let y = Q::new(B::ZERO, B::ONE);
        let gates = vec![
            Input(0),
            Input(1),
            Constant(y),
            Mul(0, 0),
            Add(3, 2),
            Mul(4, 1),
            Add(1, 5),
            Mul(6, 2),
            Mul(7, 7),
            Add(6, 8),
            Add(9, 9),
        ];
        for id in 0..gates.len() {
            compare(&Circuit::new(2, gates.clone(), id).unwrap());
        }
        compare(&Circuit::from_products(0, &[(y, &[])]).unwrap());
    }

    #[test]
    fn bounded_stack_for_long_linear_chains() {
        let mut gates = vec![Input(0)];
        gates.extend((0..65535).map(|i| Add(i, 0)));
        let c = Circuit::new(1, gates, 65535).unwrap();
        let schedule = Scheduled::new(&c, None);
        assert_eq!(schedule.scratch.len(), 6);
        assert_eq!(schedule.order.len(), 65536);
    }
}

#[cfg(test)]
mod accounting {
    use super::*;
    use crate::Gate::*;

    // Compare the actual arena with the peak of simultaneous live ranges.
    fn check(c: Circuit<Q>, expected: [usize; 6]) {
        let plan = Scheduled::new(&c, Some(Q::ZERO));
        let widths: Vec<_> = c.degrees().iter().map(|d| d + 1).collect();
        let mut last = vec![0; widths.len()];
        for (t, &id) in plan.order.iter().enumerate() {
            if let Add(a, b) | Mul(a, b) = c.gates()[id] {
                last[a] = t;
                last[b] = t;
            }
        }
        let mut live_peak = 0;
        for (t, &id) in plan.order.iter().enumerate() {
            let start = plan.slots[id].start;
            let mut live = widths[id];
            for &j in &plan.order[..t] {
                if last[j] >= t {
                    live += widths[j];
                    let other = plan.slots[j].start;
                    assert!(start + widths[id] <= other || other + widths[j] <= start);
                }
            }
            live_peak = live_peak.max(live);
        }

        let mut products = [0; 3];
        for (id, gate) in c.gates().iter().copied().enumerate() {
            if let Mul(a, b) = gate {
                for i in 0..widths[a] {
                    for j in 0..widths[b] {
                        products[0] += 1;
                        if plan.slots[id].start != NONE {
                            products[1] += 1;
                            products[2] += usize::from(i + j != 1 || plan.slots[id].linear);
                        }
                    }
                }
            }
        }
        let [full, scheduled, pruned] = products;
        assert_eq!(
            [
                widths.iter().sum(),
                live_peak,
                plan.scratch.len(),
                full,
                scheduled,
                pruned
            ],
            expected
        );
    }

    #[test]
    fn coefficient_slots_and_products_per_suffix() {
        let graph = |k, operations: &[Gate<Q>]| {
            let mut gates: Vec<_> = (0..k).map(Input).collect();
            gates.extend_from_slice(operations);
            let root = gates.len() - 1;
            Circuit::new(k, gates, root).unwrap()
        };
        // Full slots, peak live slots, arena slots and products before scheduling,
        // after scheduling and after pruning.
        check(graph(2, &[Add(0, 1)]), [6, 6, 6, 0, 0, 0]);
        check(graph(2, &[Mul(0, 1)]), [7, 7, 7, 4, 4, 2]);
        check(graph(1, &[Mul(0, 0)]), [5, 5, 5, 4, 4, 2]);
        check(graph(3, &[Mul(0, 1), Mul(3, 2)]), [13, 9, 11, 10, 10, 8]);
        check(
            graph(3, &[Mul(0, 0), Mul(3, 1), Mul(3, 2), Add(4, 5)]),
            [21, 13, 17, 16, 16, 12],
        );
        check(
            graph(6, &[Add(0, 1), Add(2, 3), Add(4, 5), Mul(6, 7), Mul(9, 8)]),
            [25, 9, 15, 10, 10, 8],
        );
        check(
            graph(
                6,
                &[
                    Add(0, 1),
                    Add(2, 3),
                    Mul(6, 7),
                    Mul(8, 4),
                    Mul(8, 5),
                    Add(9, 10),
                ],
            ),
            [31, 13, 23, 16, 16, 12],
        );
        let mut factors = Vec::new();
        for z in 4..6 {
            for b in 2..4 {
                for a in 0..2 {
                    factors.push([a, b, z]);
                }
            }
        }
        let terms: Vec<_> = factors.iter().map(|v| (Q::ONE, &v[..])).collect();
        check(
            Circuit::from_products(6, &terms).unwrap(),
            [96, 22, 25, 80, 80, 64],
        );
        check(
            Circuit::new(
                2,
                vec![
                    Input(0),
                    Input(1),
                    Mul(0, 1),
                    Mul(2, 2),
                    Mul(3, 3),
                    Mul(4, 4),
                ],
                2,
            )
            .unwrap(),
            [38, 7, 7, 119, 4, 2],
        );
        check(
            Circuit::from_products(8, &[(Q::ONE, &[0, 1, 2, 3, 4, 5, 6, 7])]).unwrap(),
            [58, 19, 46, 70, 70, 68],
        );
        check(
            Circuit::from_products(
                6,
                &[(Q::ONE, &[0, 1]), (Q::ONE, &[2, 3]), (Q::ONE, &[4, 5])],
            )
            .unwrap(),
            [27, 10, 13, 12, 12, 6],
        );
        check(
            graph(3, &[Mul(0, 1), Mul(3, 2), Constant(Q::ONE), Add(4, 5)]),
            [18, 9, 16, 10, 10, 8],
        );
        let mut mixed = vec![Add(0, 1)];
        mixed.extend((2..8).map(|i| Add(i + 8, i)));
        mixed.extend([Mul(16, 8), Mul(17, 9)]);
        check(graph(10, &mixed), [41, 9, 13, 10, 10, 8]);
    }
}
