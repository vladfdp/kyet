use super::*;
use crate::{Gate::*, round::Round};
use kyet_field::Binary64 as B;
use kyet_polynomial::UnivariatePoly;

const Y: Q = Q::new(B::ZERO, B::ONE);

fn plan(c: &Circuit<Q>, simplify: bool, omit_linear: bool) -> Demand {
    Demand::compile(c, &support(c), simplify, omit_linear)
}

fn check(c: &Circuit<Q>) {
    let point = Y + Q::ONE;
    let scalar = |x: u64| Q::new(B::from_bits(x).unwrap(), B::from_bits(3 * x + 1).unwrap());
    let endpoints = |input: usize, pair: usize| {
        let i = (7 * input + 13 * pair) as u64;
        (scalar(i + 1), scalar(2 * i + 5))
    };
    let mut full = Round::new(c);
    let mut claim = Q::ZERO;
    let mut off_cube = Q::ZERO;
    for pair in 0..4 {
        let row: Vec<_> = (0..c.input_count()).map(|i| endpoints(i, pair)).collect();
        full.push(&row);
        let at = |x: Q| {
            let inputs: Vec<_> = row.iter().map(|&(a, b)| a + (b - a) * x).collect();
            c.evaluate(&inputs).unwrap()
        };
        claim += at(Q::ZERO) + at(Q::ONE);
        off_cube += at(point);
    }
    let expected = full.finish();
    for simplify in [false, true] {
        for omit in [false, true] {
            let plan = plan(c, simplify, omit);
            let result = plan.round(c, 4, endpoints, omit.then_some(claim));
            assert_eq!(result, expected);
            assert_eq!(result.evaluate(point), off_cube);
        }
    }
}

#[test]
fn shared_product_keeps_linear_term_for_a_higher_power() {
    // In AB + AB C², AB's linear coefficient feeds power three of the
    // second term even though the root linear coefficient is omitted.
    let c = Circuit::new(
        3,
        vec![
            Input(0),
            Input(1),
            Input(2),
            Mul(0, 1),
            Mul(2, 2),
            Mul(3, 4),
            Add(5, 3),
            Mul(6, 6),
        ],
        6,
    )
    .unwrap();
    let plan = plan(&c, true, true);
    assert_eq!(&plan.powers[plan.range(3)], &[0, 1, 2]);
    assert_eq!(&plan.powers[plan.range(4)], &[0, 2]);
    assert_eq!(&plan.powers[plan.range(5)], &[0, 2, 3, 4]);
    assert_eq!(&plan.powers[plan.range(6)], &[0, 2, 3, 4]);
    assert_eq!(plan.products(), 4 + 2 + 5);
    check(&c);
}

#[test]
fn squares_prune_odd_powers_even_with_ordinary_products() {
    let c = Circuit::new(2, vec![Input(0), Input(1), Mul(0, 1), Mul(2, 2)], 3).unwrap();
    // The middle even power gets three schoolbook terms or one square.
    for (simplify, products) in [(false, 4 + 5), (true, 4 + 3)] {
        let plan = plan(&c, simplify, true);
        assert_eq!(&plan.powers[plan.range(3)], &[0, 2, 4]);
        assert_eq!(plan.products(), products);
    }
    check(&c);
}

#[test]
fn separate_reads_of_the_same_input_have_even_product_support() {
    let c = Circuit::new(1, vec![Input(0), Input(0), Mul(0, 1)], 2).unwrap();
    let plan = plan(&c, false, false);
    assert_eq!(&plan.powers[plan.range(2)], &[0, 2]);
    assert_eq!(plan.products(), 2);
    check(&c);
}

#[test]
fn sparse_products_and_constant_scaling_preserve_gaps() {
    let gates = vec![
        Input(0),
        Input(1),
        Mul(0, 0),
        Mul(2, 2),
        Mul(1, 1),
        Mul(3, 4),
        Constant(Y),
        Mul(5, 6),
        Add(7, 6),
    ];
    let c = Circuit::new(2, gates.clone(), 8).unwrap();
    let plan = plan(&c, true, false);
    assert_eq!(&plan.powers[plan.range(8)], &[0, 2, 4, 6]);
    assert_eq!(plan.products(), 6 + 4 + 4);
    for id in 0..gates.len() {
        check(&Circuit::new(2, gates.clone(), id).unwrap());
    }
}

#[test]
fn zero_branches_never_load_endpoints() {
    let gates = vec![
        Input(0),
        Constant(Q::ZERO),
        Mul(0, 1),
        Add(0, 0),
        Add(2, 3),
        Constant(Y),
        Add(4, 5),
    ];
    for (output, expected) in [(4, Q::ZERO), (5, Y), (6, Y)] {
        let c = Circuit::new(1, gates.clone(), output).unwrap();
        let plan = plan(&c, true, true);
        assert_eq!(plan.products(), 0);
        let round = |pairs| plan.round(&c, pairs, |_, _| unreachable!(), Some(Q::ZERO));
        assert_eq!(round(3), RoundPolynomial::constant(expected));
        assert_eq!(round(2), RoundPolynomial::zero());
    }
}

#[test]
fn maximum_degree_frobenius_chain_uses_two_powers_per_gate() {
    let mut gates = vec![Input(0)];
    gates.extend((0..10).map(|i| Mul(i, i)));
    let c = Circuit::new(1, gates, 10).unwrap();
    let mut expected = vec![Q::ZERO; 1025];
    expected[0] = Y.pow(1024);
    expected[1024] = (Q::ONE - Y).pow(1024);
    for simplify in [false, true] {
        let plan = plan(&c, simplify, false);
        assert_eq!(plan.products(), 20);
        assert_eq!(plan.slots(), 1 + 2 * 11);
        let round = plan.round(&c, 1, |_, _| (Y, Q::ONE), None);
        assert_eq!(round.coefficients(), expected);
    }
}

#[test]
fn unused_dense_branch_has_no_support_in_either_plan() {
    let mut gates = vec![Input(0), Input(1), Input(2)];
    // Dead powers up to degree 512 feed a dense degree-1023 product.
    gates.extend((2..513).map(|i| Mul(i, 0)));
    gates.push(Mul(512, 513));
    let root = gates.len();
    gates.push(Mul(0, 1));
    let c = Circuit::new(3, gates, root).unwrap();
    let present = support(&c);
    assert!(!present[c.offsets()[2]..c.offsets()[root]].contains(&true));
    assert_eq!(&present[row(&c, root)], &[true, true, true]);

    let (first, later) = Demand::plans(&c, false, true);
    let later = later.unwrap();
    assert_eq!(first.order, [0, 1, root]);
    assert_eq!(later.order, first.order);
    assert_eq!((first.products(), later.products()), (4, 2));
    assert_eq!((first.slots(), later.slots()), (8, 7));
    assert!(Demand::plans(&c, false, false).1.is_none());
}
