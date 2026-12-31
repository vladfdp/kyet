use super::*;
use crate::expression::MAX_GATES;
use kyet_field::Binary64 as B;

const CSE: u8 = 1;
const COMMUTE: u8 = 2;
const FACTOR: u8 = 4;
const SIMPLIFY: u8 = 8;
const COST: u8 = 16;

fn run(c: &Circuit<Q>, flags: u8) -> Circuit<Q> {
    let options = CircuitOptions {
        cse: flags & CSE != 0,
        commute: flags & COMMUTE != 0,
        factor: flags & FACTOR != 0,
        simplify: flags & SIMPLIFY != 0,
        cost: flags & COST != 0,
        demand: false,
        materialize: false,
    };
    let result = rewrite(c, options).unwrap();
    assert_eq!(result.input_count(), c.input_count());
    assert!(result.degree_bound() <= c.degree_bound());
    // Distinct off-cube coordinates and a nonzero extension component
    // distinguish powers of a table from the table itself.
    for seed in [2, 17, 253] {
        let inputs: Vec<_> = (0..c.input_count())
            .map(|i| {
                let word = seed + i as u64;
                Q::new(
                    B::from_bits(word).unwrap(),
                    B::from_bits(word * word).unwrap(),
                )
            })
            .collect();
        assert_eq!(
            result.evaluate(&inputs),
            c.evaluate(&inputs),
            "flags {flags}"
        );
    }
    result
}

fn products(c: &Circuit<Q>) -> usize {
    c.gates().iter().filter(|g| matches!(g, Mul(..))).count()
}

#[test]
fn structural_sharing_and_commuting_are_independent() {
    let c = Circuit::new(
        4,
        vec![
            Input(0),
            Input(1),
            Input(0),
            Mul(0, 1),
            Mul(2, 1),
            Mul(1, 0),
            Add(3, 4),
            Add(6, 5),
            Input(3),
        ],
        7,
    )
    .unwrap();
    assert_eq!(run(&c, 0), c);
    assert_eq!(products(&run(&c, CSE)), 2);
    let sorted = run(&c, COMMUTE);
    assert_eq!(products(&sorted), 3);
    assert!(
        sorted
            .gates()
            .iter()
            .all(|&g| !matches!(g, Add(a,b) | Mul(a,b) if a > b))
    );
    let shared = run(&c, CSE | COMMUTE);
    assert_eq!(products(&shared), 1);
    assert_eq!(
        shared.gates(),
        &[Input(0), Input(1), Mul(0, 1), Add(2, 2), Add(2, 3)]
    );
    assert_eq!(products(&run(&c, SIMPLIFY | COMMUTE)), 1);
}

#[test]
fn shared_nonlinear_operand_in_three_separate_branches() {
    // (AB+CD)E + (DC+BA)F + G(AB+CD)
    let c = Circuit::new(
        7,
        vec![
            Input(0),
            Input(1),
            Input(2),
            Input(3),
            Input(4),
            Input(5),
            Input(6),
            Mul(0, 1),
            Mul(2, 3),
            Add(7, 8),
            Mul(9, 4),
            Mul(3, 2),
            Mul(1, 0),
            Add(11, 12),
            Mul(13, 5),
            Mul(0, 1),
            Mul(2, 3),
            Add(15, 16),
            Mul(6, 17),
            Add(10, 14),
            Add(19, 18),
        ],
        20,
    )
    .unwrap();
    for flags in 0..32 {
        let optimized = run(&c, flags);
        if flags & (COMMUTE | FACTOR) == COMMUTE | FACTOR {
            assert_eq!(products(&optimized), 3);
        }
    }
    assert_eq!(products(&run(&c, CSE | COMMUTE)), 5);
}

#[test]
fn factors_across_a_product_child_and_repeats_on_new_sums() {
    let c = Circuit::from_products(5, &[(Q::ONE, &[1, 0, 2]), (Q::ONE, &[3, 0, 4])]).unwrap();
    assert_eq!(products(&run(&c, FACTOR)), 3);

    // All eight monomials of (A+B)(C+D)(E+F).
    let ids: Vec<_> = (0..8)
        .map(|i| [i & 1, 2 + (i >> 1 & 1), 4 + (i >> 2)])
        .collect();
    let terms: Vec<_> = ids.iter().map(|t| (Q::ONE, t.as_slice())).collect();
    let expanded = Circuit::from_products(6, &terms).unwrap();
    let factored = run(&expanded, CSE | COMMUTE | FACTOR | COST);
    assert_eq!(products(&factored), 2);
    assert_eq!(factored.degree_bound(), 3);
}

#[test]
fn constants_keep_both_limbs_and_nested_addends_cancel() {
    let y = Q::new(B::ZERO, B::ONE);
    let c = Circuit::new(
        2,
        vec![
            Input(0),
            Input(1),
            Constant(Q::ONE),
            Constant(y + Q::ONE),
            Constant(Q::ZERO),
            Mul(2, 0),
            Mul(1, 4),
            Add(5, 6),
            Add(7, 3),
            Add(1, 2),
            Add(8, 9),
            Add(10, 0),
        ],
        11,
    )
    .unwrap();
    for flags in 0..32 {
        let optimized = run(&c, flags);
        if flags & SIMPLIFY != 0 {
            assert_eq!(optimized.gates().len(), 3);
            assert!(optimized.gates().contains(&Constant(y)));
        }
    }
    let constant = Circuit::new(0, vec![Constant(y), Constant(y + Q::ONE), Mul(0, 1)], 2).unwrap();
    assert_eq!(
        run(&constant, SIMPLIFY).gates(),
        &[Constant(y * (y + Q::ONE))]
    );
}

#[test]
fn nested_squares_use_frobenius_without_multilinearizing() {
    let c = Circuit::new(
        2,
        vec![
            Input(0),
            Input(1),
            Mul(0, 0),
            Mul(1, 1),
            Mul(2, 2),
            Mul(3, 3),
            Mul(4, 4),
            Mul(5, 5),
            Add(6, 7),
        ],
        8,
    )
    .unwrap();
    let reduced = run(&c, SIMPLIFY | COST);
    assert_eq!(reduced.degree_bound(), 8);
    assert_eq!(
        reduced.gates(),
        &[
            Input(0),
            Input(1),
            Add(0, 1),
            Mul(2, 2),
            Mul(3, 3),
            Mul(4, 4)
        ]
    );
}

fn reused_products() -> Vec<Gate<Q>> {
    // (AB+AC)(AB·AC) still needs both products after factoring the sum.
    vec![
        Input(0),
        Input(1),
        Input(2),
        Mul(0, 1),
        Mul(0, 2),
        Add(3, 4),
        Mul(3, 4),
        Mul(5, 6),
    ]
}

#[test]
fn cost_rejects_recomputing_a_shared_product() {
    let c = Circuit::new(3, reused_products(), 7).unwrap();
    let forced = run(&c, FACTOR);
    assert!(work(&forced, false) > work(&c, false));
    assert_eq!(run(&c, FACTOR | COST), c);
}

#[test]
fn valid_deep_graph_survives_an_oversized_candidate() {
    let mut gates = reused_products();
    gates.push(Constant(Q::ONE));
    gates.push(Mul(7, 8));
    gates.extend((gates.len()..MAX_GATES).map(|i| Mul(i - 1, 8)));
    let c = Circuit::new(3, gates, MAX_GATES - 1).unwrap();
    assert_eq!(run(&c, FACTOR), c);
}

#[test]
fn additive_aliases_cancel_without_removing_a_product_consumer() {
    // S = A+B. In ((S+0)+C) + (C+(1·S)) + S·D the two additive uses of
    // S disappear. The product still needs S, even without structural reuse.
    let c = Circuit::new(
        5,
        vec![
            Input(0),
            Input(1),
            Input(2),
            Input(3),
            Constant(Q::ZERO),
            Constant(Q::ONE),
            Add(0, 1),
            Add(6, 4),
            Mul(5, 6),
            Add(7, 2),
            Add(2, 8),
            Add(9, 10),
            Mul(6, 3),
            Add(11, 12),
            Input(4),
        ],
        13,
    )
    .unwrap();
    for flags in 0..32 {
        if flags & SIMPLIFY != 0 {
            let result = run(&c, flags);
            assert_eq!(result.gates().len(), 5);
            assert_eq!(products(&result), 1);
            assert!(!result.gates().contains(&Input(2)));
        }
    }
}

#[test]
fn surviving_alias_can_outlive_its_first_structural_representative() {
    // The first two copies of AB cancel. The last two must still become
    // a single square even if the first class representative is now dead.
    let c = Circuit::new(
        2,
        vec![
            Input(0),
            Input(1),
            Mul(0, 1),
            Input(0),
            Input(1),
            Mul(3, 4),
            Add(2, 5),
            Input(0),
            Input(1),
            Mul(7, 8),
            Input(0),
            Input(1),
            Mul(10, 11),
            Mul(9, 12),
            Add(6, 13),
        ],
        14,
    )
    .unwrap();
    for flags in [SIMPLIFY, SIMPLIFY | CSE] {
        let result = run(&c, flags);
        assert_eq!(result.degree_bound(), 4);
        assert_eq!(result.gates(), &[Input(0), Input(1), Mul(0, 1), Mul(2, 2)]);
    }
}

#[test]
fn both_edges_of_a_doubled_sum_stop_flattening() {
    // A single consumer reads each preceding sum twice. Flattening through
    // those shared edges would unfold the DAG into 2^19 input occurrences.
    let mut gates = vec![Input(0), Input(1), Add(0, 1)];
    gates.extend((2..20).map(|id| Add(id, id)));
    let c = Circuit::new(2, gates, 20).unwrap();
    assert_eq!(run(&c, CSE | COMMUTE | FACTOR), c);
    let zero = run(&c, SIMPLIFY | FACTOR);
    assert_eq!(zero.gates(), &[Constant(Q::ZERO)]);
}

#[test]
fn same_factor_in_two_term_positions_is_a_group() {
    let c = Circuit::new(1, vec![Input(0), Mul(0, 0), Add(1, 1)], 2).unwrap();
    let result = run(&c, FACTOR);
    assert_eq!(result.gates(), &[Input(0), Add(0, 0), Mul(0, 1)]);
}
