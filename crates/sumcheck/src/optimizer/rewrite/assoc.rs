//! One-time matching of differently associated sums.

use super::*;

/// Match exact ordered leaves, or their sorted multiset when commuting.
/// CSE has already made gate IDs canonical. Keep shared sums as leaves.
/// Each eligible nested sum belongs to exactly one boundary, so storing
/// all signatures costs O(g) words and comparison work is O(g log g).
pub(super) fn schedule(gates: &[Gate<Q>], users: &mut [Use], commute: bool) -> bool {
    let mut first = BTreeMap::new();
    let mut stack = Vec::new();
    let mut matched = false;
    for (root, &gate) in gates.iter().enumerate() {
        let Add(a, b) = gate else { continue };
        let nested = |i: usize| users[i] == Use::OneAdd && matches!(gates[i], Add(..));
        if users[root] != Use::Boundary || !(nested(a) || nested(b)) {
            continue;
        }
        let mut leaves = Vec::new();
        stack.extend([b, a]);
        while let Some(i) = stack.pop() {
            if users[i] == Use::OneAdd
                && let Add(x, y) = gates[i]
            {
                stack.extend([y, x]);
            } else {
                leaves.push(i);
            }
        }
        if commute {
            leaves.sort_unstable();
        }
        if let Some(peer) = first.insert(leaves, root) {
            users[peer] = Use::Associate;
            users[root] = Use::Associate;
            matched = true;
        }
    }
    if matched {
        for (i, &gate) in gates.iter().enumerate().rev() {
            if matches!(users[i], Use::Associate | Use::Inline)
                && let Add(a, b) = gate
            {
                for child in [a, b] {
                    if users[child] == Use::OneAdd && matches!(gates[child], Add(..)) {
                        users[child] = Use::Inline;
                    }
                }
            }
        }
    }
    matched
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn association_exposes_a_shared_factor() {
        // (A+(B+C))D + ((A+B)+C)E = (A+B+C)(D+E).
        let c = Circuit::new(
            5,
            vec![
                Input(0),
                Input(1),
                Input(2),
                Input(3),
                Input(4),
                Add(1, 2),
                Add(0, 5),
                Mul(6, 3),
                Add(0, 1),
                Add(8, 2),
                Mul(9, 4),
                Add(7, 10),
            ],
            11,
        )
        .unwrap();
        for commute in [false, true] {
            let options = CircuitOptions {
                cse: true,
                factor: true,
                commute,
                ..Default::default()
            };
            let out = rewrite(&c, options).unwrap();
            assert_eq!(
                out.gates().iter().filter(|g| matches!(g, Mul(..))).count(),
                1
            );
            let input = [Q::ONE, Q::ZERO, Q::ZERO, Q::ONE, Q::ZERO];
            assert_eq!(out.evaluate(&input), Ok(Q::ONE));
        }
    }

    #[test]
    fn association_survives_compaction_and_exposes_cancellation() {
        // Removing the zero shifts both signatures before the next pass.
        // Equal D factors then cancel the two differently associated products.
        let c = Circuit::new(
            4,
            vec![
                Input(0),
                Constant(Q::ZERO),
                Add(0, 1),
                Input(1),
                Input(2),
                Input(3),
                Add(3, 4),
                Add(2, 6),
                Mul(7, 5),
                Add(2, 3),
                Add(9, 4),
                Mul(10, 5),
                Add(8, 11),
            ],
            12,
        )
        .unwrap();
        for commute in [false, true] {
            let options = CircuitOptions {
                cse: true,
                simplify: true,
                commute,
                ..Default::default()
            };
            assert_eq!(rewrite(&c, options).unwrap().gates(), &[Constant(Q::ZERO)]);
        }
    }
}
