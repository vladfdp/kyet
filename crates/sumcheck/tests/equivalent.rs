//! Equivalent circuits and column orders must give identical round messages.

mod oracle;

use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{Circuit, Gate::*, Prover, RoundPolynomial, Table, Verifier, initial_claim};
use oracle::{base, indexed, q, remaining, values};

#[derive(Debug, PartialEq)]
struct Transcript {
    sum: Q,
    rounds: Vec<(RoundPolynomial<Q>, Q)>,
}

fn transcript(c: &Circuit<Q>, tables: &[Table<'_>], terms: &[(Q, &[usize])]) -> Transcript {
    let point = [q(2, 1 << 63), q(0, 1), q(7, 9)];
    let n = point.len();
    let expected = |prefix: &[Q]| remaining(tables, n, prefix, &|v| indexed(terms, v));
    let sum = initial_claim(c, n, tables).unwrap();
    assert_eq!(sum, expected(&[]));
    let mut p = Prover::new(c, n, tables).unwrap();
    let mut v = Verifier::new(c, n, sum).unwrap();
    let mut rounds = Vec::new();
    for (i, &r) in point.iter().enumerate() {
        let g = p.round_polynomial().unwrap();
        for j in 0..=c.degree_bound() {
            let mut prefix = point;
            prefix[i] = q(j as u64, 0);
            assert_eq!(g.evaluate(prefix[i]), expected(&prefix[..=i]));
        }
        v.receive_round(g.clone()).unwrap();
        v.bind(r).unwrap();
        p.bind(r).unwrap();
        assert_eq!(v.claim(), expected(&point[..=i]));
        rounds.push((g, v.claim()));
    }
    let inputs = values(tables, &point);
    assert_eq!(p.finish().unwrap(), inputs);
    let terminal = v.finish().unwrap();
    assert_eq!(terminal.point, point);
    terminal.check(c, &inputs).unwrap();
    Transcript { sum, rounds }
}

#[test]
fn factored_shared_and_expanded_agree_away_from_the_cube() {
    let columns: Vec<_> = (0..6u64)
        .map(|k| {
            let row = (0..8u64)
                .map(|i| base(((k + 1) * (i + 3)).rotate_left((k * i) as u32)))
                .collect();
            Mle::from_evaluations(row).unwrap()
        })
        .collect();
    let tables: Vec<_> = columns.iter().map(Table::Base).collect();
    let graph = |tail: &[_]| {
        let mut gates: Vec<_> = (0..6).map(Input).collect();
        gates.extend_from_slice(tail);
        let output = gates.len() - 1;
        Circuit::new(6, gates, output).unwrap()
    };
    let factored = graph(&[Add(0, 1), Add(2, 3), Add(4, 5), Mul(6, 7), Mul(9, 8)]);
    let shared = graph(&[
        Add(0, 1),
        Add(2, 3),
        Mul(6, 7),
        Mul(8, 4),
        Mul(8, 5),
        Add(9, 10),
    ]);
    let factors: Vec<_> = (0..8)
        .map(|i| [i & 1, 2 + ((i >> 1) & 1), 4 + (i >> 2)])
        .collect();
    let terms: Vec<_> = factors.iter().map(|t| (Q::ONE, t.as_slice())).collect();
    let expanded = Circuit::from_products(6, &terms).unwrap();
    let expected = transcript(&factored, &tables, &terms);
    for other in [shared, expanded] {
        assert_eq!(transcript(&other, &tables, &terms), expected);
    }
}

#[test]
fn all_orders_of_selector_base_and_extension_agree() {
    let s = Mle::from_evaluations(
        [false, true, false, true, true, true, true, false]
            .map(F2::from)
            .to_vec(),
    )
    .unwrap();
    let w = Mle::from_evaluations([0, 1 << 63, 1, 3, 7, 5, 11, 13].map(base).to_vec()).unwrap();
    let e = Mle::from_evaluations((0..8).map(|i| q(2 * i + 1, 9 - i)).collect()).unwrap();
    let tables = [Table::Bit(&s), Table::Base(&w), Table::Extension(&e)];
    let terms: &[(Q, &[usize])] = &[(Q::ONE, &[0, 1, 2])];
    let cubic = Circuit::from_products(3, terms).unwrap();
    let expected = transcript(&cubic, &tables, terms);
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let columns = order.map(|i| tables[i]);
        assert_eq!(transcript(&cubic, &columns, terms), expected);
        // Keep the original grouping (S·W)·Q even when Q comes first.
        let [a, b, z] = [0, 1, 2].map(|i| order.iter().position(|&id| id == i).unwrap());
        let mapped = Circuit::new(
            3,
            vec![Input(0), Input(1), Input(2), Mul(a, b), Mul(3, z)],
            4,
        )
        .unwrap();
        assert_eq!(transcript(&mapped, &columns, terms), expected);
    }
}
