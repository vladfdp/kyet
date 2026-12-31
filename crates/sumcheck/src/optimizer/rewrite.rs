//! Algebraic rewrites on the public circuit, before seeing any tables.

use alloc::{
    collections::{BTreeMap, BTreeSet},
    vec,
    vec::Vec,
};
use core::cmp::Reverse;
use kyet_field::{Field, Quadratic128 as Q};

use super::CircuitOptions;
use crate::{Circuit, Error, Gate, Gate::*, expression::MAX_DEGREE};

/// Returns an equivalent DAG in the original input order.
///
/// First do local rewrites, so shared sums are visible before reassociation.
/// Each subsequent pass can expose another Frobenius layer or common factor.
/// At most log₂(MAX_DEGREE) such passes keep planning O(g log g) in the
/// original gate count g. Temporary storage is O(g), including rejected DAGs.
pub(super) fn rewrite(c: &Circuit<Q>, options: CircuitOptions) -> Result<Circuit<Q>, Error> {
    if !(options.cse || options.commute || options.factor || options.simplify) {
        return Ok(c.clone());
    }
    let mut current = pass(c, options, false)?;
    if options.factor || options.simplify {
        for _ in 0..MAX_DEGREE.ilog2() {
            let next = match pass(&current, options, true) {
                Ok(next) => next,
                Err(Error::ResourceLimit) => break,
                Err(error) => return Err(error),
            };
            if next == current
                || next.gates().len() > 2 * c.gates().len()
                || (options.cost
                    && work(&next, options.simplify) > work(&current, options.simplify))
            {
                break;
            }
            current = next;
        }
    }
    Ok(current)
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

fn remap(gate: Gate<Q>, ids: &[usize]) -> Gate<Q> {
    match gate {
        Add(a, b) => Add(ids[a], ids[b]),
        Mul(a, b) => Mul(ids[a], ids[b]),
        leaf => leaf,
    }
}

fn pass(c: &Circuit<Q>, options: CircuitOptions, sums: bool) -> Result<Circuit<Q>, Error> {
    let gates = c.gates();
    let users = uses(gates, c.output());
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
        if users[id] == Use::Dead {
            continue;
        }
        if sums && let Add(a, b) = gate {
            if users[id] == Use::OneAdd {
                continue;
            }
            terms.clear();
            stack.extend([b, a]);
            while let Some(i) = stack.pop() {
                if users[i] == Use::OneAdd
                    && let Add(x, y) = gates[i]
                {
                    stack.extend([y, x]);
                } else {
                    terms.push(ids[i]);
                }
            }
            if options.simplify {
                dag.simplify(&mut terms);
            }
            if options.factor {
                dag.factor(&mut terms);
            }
            ids[id] = dag.join(&terms);
        } else {
            ids[id] = dag.emit(remap(gate, &ids));
        }
    }
    dag.finish(c.input_count(), ids[c.output()])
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

    // Nominate both factors and each immediate product child's factors.
    // The six-candidate cap avoids expanding shared subgraphs. Each entry
    // represents factor × rest, optionally multiplied by an outer sibling.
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
            let mut nominate = |factor: usize, rest, outer| {
                let group = groups.entry(self.classes[factor]).or_default();
                if group.last().is_none_or(|p| p.index != index) {
                    group.push(Part {
                        index,
                        factor,
                        rest,
                        outer,
                    });
                }
            };
            nominate(a, b, None);
            nominate(b, a, None);
            for (child, outer) in [(a, b), (b, a)] {
                if let Mul(x, y) = self.gates[child] {
                    nominate(x, y, Some(outer));
                    nominate(y, x, Some(outer));
                }
            }
        }
        let mut groups: Vec<_> = groups.into_values().filter(|g| g.len() > 1).collect();
        if groups.is_empty() {
            return;
        }
        // Prefer larger groups, then factors requiring no reassociation.
        groups.sort_unstable_by_key(|g| (Reverse(g.len()), g[0].outer.is_some(), g[0].factor));
        let mut taken = vec![false; terms.len()];
        let mut result = Vec::new();
        let mut residuals = Vec::new();
        for mut group in groups {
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
    fn finish(mut self, inputs: usize, output: usize) -> Result<Circuit<Q>, Error> {
        let mut len = 0;
        for (old, usage) in uses(&self.gates, output).into_iter().enumerate() {
            if usage != Use::Dead {
                self.gates[len] = remap(self.gates[old], &self.classes);
                self.classes[old] = len;
                len += 1;
            }
        }
        self.gates.truncate(len);
        self.gates.shrink_to_fit();
        Circuit::new(inputs, self.gates, self.classes[output])
    }
}

#[cfg(test)]
#[path = "rewrite_tests.rs"]
mod tests;
