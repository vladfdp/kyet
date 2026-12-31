//! Algebraic rewrites on the public circuit, before seeing any tables.

mod assoc;

use alloc::{
    collections::{BTreeMap, BTreeSet},
    vec,
    vec::Vec,
};
use core::cmp::Reverse;
use kyet_field::{Field, Quadratic128 as Q};

use super::{CircuitOptions, remap};
use crate::{Circuit, Error, Gate, Gate::*, expression::MAX_DEGREE};

/// Returns an equivalent DAG in the original input order.
///
/// First do local rewrites, so shared sums are visible before reassociation.
/// The first pass matches differently associated sums in O(g log g).
/// A linear scan of the structural classes marks other sums with cancellation,
/// constant folding, Frobenius or common-factor opportunities for another pass.
/// At most log₂(MAX_DEGREE) such passes keep planning O(g log g) in the
/// original gate count g. Temporary storage is O(g), including rejected DAGs.
pub(super) fn rewrite(c: &Circuit<Q>, options: CircuitOptions) -> Result<Circuit<Q>, Error> {
    if !(options.cse || options.factor || options.simplify) {
        return if options.commute {
            ordered(c)
        } else {
            Ok(c.clone())
        };
    }
    let (mut current, mut schedule) = pass(c, options, &uses(c.gates(), c.output()))?;
    for _ in 0..MAX_DEGREE.ilog2() {
        let Some(users) = schedule else { break };
        let (next, again) = match pass(&current, options, &users) {
            Ok(next) => next,
            Err(Error::ResourceLimit) => break,
            Err(error) => return Err(error),
        };
        if next == current
            || next.gates().len() > 2 * c.gates().len()
            || (options.cost && work(&next, options.simplify) > work(&current, options.simplify))
        {
            break;
        }
        current = next;
        schedule = again;
    }
    Ok(current)
}

// Ordering alone needs neither structural classes nor a dictionary.
fn ordered(c: &Circuit<Q>) -> Result<Circuit<Q>, Error> {
    let users = uses(c.gates(), c.output());
    let mut ids = vec![0; c.output() + 1];
    let mut gates = Vec::with_capacity(users.iter().filter(|&&u| u != Use::Dead).count());
    for (id, &gate) in c.gates().iter().enumerate() {
        if users[id] == Use::Dead {
            continue;
        }
        ids[id] = gates.len();
        gates.push(match remap(gate, &ids) {
            Add(a, b) if a > b => Add(b, a),
            Mul(a, b) if a > b => Mul(b, a),
            g => g,
        });
    }
    Circuit::new(c.input_count(), gates, ids[c.output()])
}

// Charge each live gate once, even when several other gates use it.
// Count one unit per written coefficient and per product or field square.
fn work(c: &Circuit<Q>, squares: bool) -> u64 {
    let width = |i: usize| (c.degrees()[i] + 1) as u64;
    c.gates()
        .iter()
        .enumerate()
        .map(|(i, gate)| {
            width(i)
                + match *gate {
                    Mul(a, b) if squares && a == b => width(a),
                    Mul(a, b) => width(a) * width(b),
                    _ => 0,
                }
        })
        .sum()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    Dead,
    OneAdd,
    Boundary,
    Regroup,
    Associate,
    Inline,
}

// Flatten only at a sole addition consumer. In particular S + S has two
// edges to S, so no sum is visited twice even in a deeply shared DAG.
fn uses(gates: &[Gate<Q>], output: usize) -> Vec<Use> {
    let mut uses = vec![Use::Dead; gates.len()];
    uses[output] = Use::Boundary;
    for id in (0..=output).rev() {
        if uses[id] != Use::Dead
            && let Add(a, b) | Mul(a, b) = gates[id]
        {
            for i in [a, b] {
                uses[i] = if matches!(gates[id], Add(..)) && uses[i] == Use::Dead {
                    Use::OneAdd
                } else {
                    Use::Boundary
                };
            }
        }
    }
    uses
}

fn pass(
    c: &Circuit<Q>,
    options: CircuitOptions,
    users: &[Use],
) -> Result<(Circuit<Q>, Option<Vec<Use>>), Error> {
    let gates = c.gates();
    let mut local = true;
    let mut ids = vec![0; gates.len()];
    let mut dag = Builder {
        options,
        gates: Vec::with_capacity(gates.len()),
        classes: Vec::with_capacity(gates.len()),
        first: BTreeMap::new(),
    };
    let mut stack = Vec::new();
    let mut terms = Vec::new();
    for (id, &gate) in gates.iter().enumerate() {
        if matches!(users[id], Use::Dead | Use::Inline) {
            continue;
        }
        if matches!(users[id], Use::Regroup | Use::Associate)
            && let Add(a, b) = gate
        {
            local = false;
            terms.clear();
            stack.extend([b, a]);
            while let Some(i) = stack.pop() {
                if users[i] == Use::Inline
                    && let Add(x, y) = gates[i]
                {
                    stack.extend([y, x]);
                } else {
                    terms.push(ids[i]);
                }
            }
            if users[id] == Use::Associate && options.commute {
                terms.sort_unstable();
            }
            if options.simplify {
                dag.simplify(&mut terms);
            }
            if options.factor {
                let before = terms.len();
                dag.factor(&mut terms);
                // Join a single residual pair of inputs before adding the
                // extracted product. Reordering
                // unrelated powers can widen their intermediate sums.
                if options.cse
                    && options.commute
                    && terms.len() < before
                    && terms.len() == 3
                    && terms
                        .iter()
                        .filter(|&&i| matches!(dag.gates[i], Input(_)))
                        .count()
                        == 2
                {
                    terms.sort_unstable_by_key(|&i| (!matches!(dag.gates[i], Input(_)), i));
                }
            }
            ids[id] = dag.join(&terms);
        } else {
            ids[id] = dag.emit(remap(gate, &ids));
        }
    }
    dag.finish(c.input_count(), ids[c.output()], local)
}

// Exact keys implement structural hash-consing with a deterministic ordered
// dictionary. Comparing both limbs keeps every extension constant distinct.
#[derive(PartialOrd, Ord, PartialEq, Eq)]
enum Key {
    Input(usize),
    Constant(u64, u64),
    Add(usize, usize),
    Mul(usize, usize),
}

struct Builder {
    options: CircuitOptions,
    gates: Vec<Gate<Q>>,
    // Even without CSE, algebraic rewrites can recognize equivalent operands.
    classes: Vec<usize>,
    first: BTreeMap<Key, usize>,
}

impl Builder {
    fn emit(&mut self, mut gate: Gate<Q>) -> usize {
        if self.options.simplify
            && let Add(a, b) | Mul(a, b) = gate
        {
            let same = self.classes[a] == self.classes[b];
            gate = match (gate, self.gates[a], self.gates[b]) {
                (Add(..), _, _) if same => Constant(Q::ZERO),
                (Add(..), Constant(x), Constant(y)) => Constant(x + y),
                (Mul(..), Constant(x), Constant(y)) => Constant(x * y),
                (Add(..), Constant(x), _) if x.is_zero() => return b,
                (Add(..), _, Constant(y)) if y.is_zero() => return a,
                (Mul(..), Constant(x), _) if x.is_one() => return b,
                (Mul(..), _, Constant(y)) if y.is_one() => return a,
                (Mul(..), Constant(x), _) if x.is_zero() => return a,
                (Mul(..), _, Constant(y)) if y.is_zero() => return b,
                (Mul(..), _, _) if same => Mul(a, a),
                _ => gate,
            };
        }
        let order = |a, b| {
            if self.options.commute && a > b {
                (b, a)
            } else {
                (a, b)
            }
        };
        let key = match gate {
            Input(i) => Key::Input(i),
            Constant(x) => {
                let (lo, hi) = x.into_components();
                Key::Constant(lo.to_bits(), hi.to_bits())
            }
            Add(a, b) | Mul(a, b) => {
                let (x, y) = order(self.classes[a], self.classes[b]);
                let (a, b) = order(a, b);
                if matches!(gate, Add(..)) {
                    gate = Add(a, b);
                    Key::Add(x, y)
                } else {
                    gate = Mul(a, b);
                    Key::Mul(x, y)
                }
            }
        };
        let id = self.gates.len();
        let class = *self.first.entry(key).or_insert(id);
        if self.options.cse && id != class {
            return class;
        }
        self.classes.push(class);
        self.gates.push(gate);
        id
    }

    fn join(&mut self, terms: &[usize]) -> usize {
        terms
            .iter()
            .copied()
            .reduce(|a, b| self.emit(Add(a, b)))
            .unwrap_or_else(|| self.emit(Constant(Q::ZERO)))
    }

    fn simplify(&mut self, terms: &mut Vec<usize>) {
        let mut odd = BTreeSet::new();
        let mut constant = Q::ZERO;
        for &i in terms.iter() {
            if let Constant(x) = self.gates[i] {
                constant += x;
            } else if !odd.insert(self.classes[i]) {
                odd.remove(&self.classes[i]);
            }
        }
        terms.retain(|&i| odd.remove(&self.classes[i]));

        // Frobenius is additive on formal polynomials. Repeated gates are
        // still genuine squares, including away from the Boolean cube.
        let mut roots = Vec::new();
        let square = |i: usize| match self.gates[i] {
            Mul(a, b) if a == b => Some(a),
            _ => None,
        };
        roots.extend(terms.iter().copied().filter_map(square));
        if roots.len() >= 2 {
            terms.retain(|&i| square(i).is_none());
            let sum = self.join(&roots);
            terms.push(self.emit(Mul(sum, sum)));
        }
        if !constant.is_zero() {
            terms.push(self.emit(Constant(constant)));
        }
    }

    // Keep the opportunity check and the grouping pass on the same six
    // possible factors, including both immediate product children.
    fn nominate(&self, a: usize, b: usize, mut visit: impl FnMut(usize, usize, Option<usize>)) {
        visit(a, b, None);
        visit(b, a, None);
        for (child, outer) in [(a, b), (b, a)] {
            if let Mul(x, y) = self.gates[child] {
                visit(x, y, Some(outer));
                visit(y, x, Some(outer));
            }
        }
    }

    // Only regroup when flattening can expose an actual algebraic rewrite.
    // Otherwise a left fold followed by ordering can rotate a sum on every
    // pass, discarding the original association and rebuilding the dictionary.
    fn mark_sums(&self, users: &mut [Use]) -> bool {
        if !(self.options.simplify || self.options.factor) {
            return false;
        }
        // Stamp classes with the current root instead of clearing a whole
        // array per sum. Gate zero can never be an addition.
        #[derive(Clone, Copy, Default)]
        struct Seen {
            term_root: usize,
            factor_root: usize,
            position: usize,
        }
        let mut seen = Vec::new();
        let mut region = Vec::new();
        let mut changed = false;
        for (root, &gate) in self.gates.iter().enumerate() {
            let Add(a, b) = gate else { continue };
            if users[root] != Use::Boundary {
                continue;
            }
            // A standalone pair has already received all local reductions.
            // Two products may still share a factor or be two squares.
            let nested = |i: usize| users[i] == Use::OneAdd && matches!(self.gates[i], Add(..));
            if !nested(a)
                && !nested(b)
                && !matches!((self.gates[a], self.gates[b]), (Mul(..), Mul(..)))
            {
                continue;
            }
            if seen.is_empty() {
                seen.resize(self.gates.len(), Seen::default());
            }
            region.clear();
            region.extend([a, b]);
            let (mut constant, mut square, mut useful) = (false, false, false);
            let mut pos = 0;
            while pos < region.len() {
                let i = region[pos];
                pos += 1;
                if users[i] == Use::OneAdd
                    && let Add(x, y) = self.gates[i]
                {
                    region.extend([x, y]);
                    continue;
                }
                if useful {
                    continue;
                }
                if self.options.simplify {
                    let term = &mut seen[self.classes[i]];
                    useful |= term.term_root == root;
                    term.term_root = root;
                    match self.gates[i] {
                        Constant(_) => useful |= core::mem::replace(&mut constant, true),
                        Mul(x, y) if x == y => useful |= core::mem::replace(&mut square, true),
                        _ => {}
                    }
                }
                if self.options.factor
                    && let Mul(x, y) = self.gates[i]
                {
                    self.nominate(x, y, |factor, _, _| {
                        let found = &mut seen[self.classes[factor]];
                        // Multiple occurrences in one term do not form a group.
                        useful |= found.factor_root == root && found.position != pos;
                        found.factor_root = root;
                        found.position = pos;
                    });
                }
            }
            if useful {
                changed = true;
                users[root] = Use::Regroup;
                for &i in &region {
                    if users[i] == Use::OneAdd && matches!(self.gates[i], Add(..)) {
                        users[i] = Use::Inline;
                    }
                }
            }
        }
        changed
    }

    // Each entry represents factor × rest, optionally multiplied by an outer sibling.
    fn factor(&mut self, terms: &mut Vec<usize>) {
        struct Part {
            index: usize,
            factor: usize,
            rest: usize,
            outer: Option<usize>,
        }
        let mut groups = BTreeMap::<usize, Vec<Part>>::new();
        for (index, &id) in terms.iter().enumerate() {
            let Mul(a, b) = self.gates[id] else { continue };
            self.nominate(a, b, |factor, rest, outer| {
                let group = groups.entry(self.classes[factor]).or_default();
                if group.last().is_none_or(|p| p.index != index) {
                    group.push(Part {
                        index,
                        factor,
                        rest,
                        outer,
                    });
                }
            });
        }
        let mut groups: Vec<_> = groups
            .into_iter()
            .filter(|(_, g)| g.len() > 1)
            .map(|(class, g)| {
                // Count all reassociations so swapping the first two addends
                // cannot change the cost of the same candidate group.
                let nested = g.iter().filter(|p| p.outer.is_some()).count();
                ((Reverse(g.len()), nested, class), g)
            })
            .collect();
        if groups.is_empty() {
            return;
        }
        groups.sort_unstable_by_key(|(key, _)| *key);
        let mut taken = vec![false; terms.len()];
        let mut result = Vec::new();
        let mut residuals = Vec::new();
        for (_, mut group) in groups {
            group.retain(|p| !taken[p.index]);
            if group.len() < 2 {
                continue;
            }
            let factor = group[0].factor;
            residuals.clear();
            for p in group {
                taken[p.index] = true;
                residuals.push(match p.outer {
                    Some(x) => self.emit(Mul(p.rest, x)),
                    None => p.rest,
                });
            }
            let sum = self.join(&residuals);
            result.push(self.emit(Mul(factor, sum)));
        }
        result.extend(
            terms
                .iter()
                .zip(taken)
                .filter_map(|(&i, used)| (!used).then_some(i)),
        );
        *terms = result;
    }

    // Remove superseded products and subtrees made dead by cancellation.
    fn finish(
        mut self,
        inputs: usize,
        output: usize,
        local: bool,
    ) -> Result<(Circuit<Q>, Option<Vec<Use>>), Error> {
        // Release the ordered dictionary before staging the next pass.
        self.first.clear();
        let mut users = uses(&self.gates, output);
        // The first pass matches differently associated copies once.
        // Later passes only regroup for a concrete algebraic change.
        let matched = local
            && self.options.cse
            && (self.options.factor || self.options.simplify)
            && assoc::schedule(&self.gates, &mut users, self.options.commute);
        let again = self.mark_sums(&mut users) || matched;
        let mut len = 0;
        for old in 0..users.len() {
            if users[old] != Use::Dead {
                users[len] = users[old];
                self.gates[len] = remap(self.gates[old], &self.classes);
                self.classes[old] = len;
                len += 1;
            }
        }
        self.gates.truncate(len);
        self.gates.shrink_to_fit();
        users.truncate(len);
        let circuit = Circuit::new(inputs, self.gates, self.classes[output])?;
        Ok((circuit, again.then_some(users)))
    }
}

#[cfg(test)]
#[path = "rewrite_tests.rs"]
mod tests;

#[cfg(test)]
mod scheduling {
    use super::*;

    fn options() -> CircuitOptions {
        CircuitOptions {
            cse: true,
            commute: true,
            simplify: true,
            factor: true,
            ..CircuitOptions::default()
        }
    }

    #[test]
    fn one_square_does_not_trigger_a_regrouping_pass() {
        // Both copies of X belong to the same term of (X²+YZ)+(Z+T).
        let c = Circuit::new(
            4,
            vec![
                Input(0),
                Input(1),
                Input(2),
                Input(3),
                Mul(0, 0),
                Mul(1, 2),
                Add(4, 5),
                Add(2, 3),
                Add(6, 7),
            ],
            8,
        )
        .unwrap();
        let (local, next) = pass(&c, options(), &uses(c.gates(), c.output())).unwrap();
        assert_eq!(local, c);
        assert!(next.is_none());
    }

    #[test]
    fn untouched_sum_keeps_its_association_when_another_is_factored() {
        // Removing 0 shifts the marked gate IDs. The left sum should retain
        // (A+B)+(C+D), so the new factorization A(C+D) can share its child.
        let c = Circuit::new(
            4,
            vec![
                Input(0),
                Constant(Q::ZERO),
                Add(0, 1),
                Input(1),
                Input(2),
                Input(3),
                Add(2, 3),
                Add(4, 5),
                Add(6, 7),
                Mul(2, 4),
                Mul(2, 5),
                Add(9, 10),
                Mul(8, 11),
            ],
            12,
        )
        .unwrap();
        let result = rewrite(&c, options()).unwrap();
        assert_eq!(
            result.gates(),
            &[
                Input(0),
                Input(1),
                Input(2),
                Input(3),
                Add(0, 1),
                Add(2, 3),
                Add(4, 5),
                Mul(0, 5),
                Mul(6, 7),
            ]
        );
    }
}

#[cfg(test)]
mod shared_sums {
    use super::*;
    use kyet_field::Binary64 as B;

    const Y: Q = Q::new(B::ZERO, B::ONE);

    fn options(commute: bool) -> CircuitOptions {
        CircuitOptions {
            cse: true,
            factor: true,
            commute,
            ..Default::default()
        }
    }

    #[test]
    fn two_signatures_can_share_an_opaque_sum() {
        // S = A+B. Match (S+(C+D))E + ((S+C)+D)F without inlining S.
        let c = Circuit::new(
            6,
            vec![
                Input(0),
                Input(1),
                Input(2),
                Input(3),
                Input(4),
                Input(5),
                Add(0, 1),
                Add(2, 3),
                Add(6, 7),
                Mul(8, 4),
                Add(6, 2),
                Add(10, 3),
                Mul(11, 5),
                Add(9, 12),
            ],
            13,
        )
        .unwrap();
        for commute in [false, true] {
            let opts = options(commute);
            let (_, next) = pass(&c, opts, &uses(c.gates(), c.output())).unwrap();
            let next = next.unwrap();
            assert!(next[6] == Use::Boundary);
            assert!(next[7] == Use::Inline && next[10] == Use::Inline);
            assert!(next[8] == Use::Associate && next[11] == Use::Associate);
            let out = rewrite(&c, opts).unwrap();
            assert_eq!(
                out.gates().iter().filter(|g| matches!(g, Mul(..))).count(),
                1
            );
            let input = [Q::ONE, Y, Y.square(), Q::ZERO, Y, Q::ONE];
            let [a, b, x, d, e, f] = input;
            assert_eq!(out.evaluate(&input), Ok((a + b + x + d) * (e + f)));
        }
    }

    #[test]
    fn a_product_consumer_keeps_a_shared_sum_opaque() {
        // (A+(B+C))D + ((A+B)+C)E + (B+C)F. Expanding B+C would
        // match the first two factors by duplicating the shared sum.
        let c = Circuit::new(
            6,
            vec![
                Input(0),
                Input(1),
                Input(2),
                Input(3),
                Input(4),
                Input(5),
                Add(1, 2),
                Add(0, 6),
                Mul(7, 3),
                Add(0, 1),
                Add(9, 2),
                Mul(10, 4),
                Mul(6, 5),
                Add(8, 11),
                Add(13, 12),
            ],
            14,
        )
        .unwrap();
        let users = uses(c.gates(), c.output());
        assert!(users[6] == Use::Boundary && users[9] == Use::OneAdd);
        for commute in [false, true] {
            let (_, next) = pass(&c, options(commute), &users).unwrap();
            assert!(next.is_none());
        }
    }

    #[test]
    fn signatures_distinguish_multiplicities_even_at_equal_length() {
        // S = A+B. The leaves [S,C,C] and [S,C,S] have the same
        // support. With simplification off they must stay distinct.
        let c = Circuit::new(
            5,
            vec![
                Input(0),
                Input(1),
                Input(2),
                Input(3),
                Input(4),
                Add(0, 1),
                Add(2, 2),
                Add(5, 6),
                Mul(7, 3),
                Add(5, 2),
                Add(9, 5),
                Mul(10, 4),
                Add(8, 11),
            ],
            12,
        )
        .unwrap();
        for commute in [false, true] {
            let (out, next) = pass(&c, options(commute), &uses(c.gates(), c.output())).unwrap();
            assert!(next.is_none());
            let input = [Q::ONE, Y, Y.square(), Y, Q::ONE];
            let [a, b, x, d, e] = input;
            assert_eq!(out.evaluate(&input), Ok((a + b) * d + x * e));
        }
    }
}
