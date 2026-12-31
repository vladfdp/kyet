//! Differential tests of the benchmark-only selector kernels.

#[path = "../benches/support/fastsel_core.rs"]
mod fastsel_core;

use fastsel_core::masked;
use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{Circuit, CompressedRound, Prover, Table, Verifier, initial_claim};
use kyet_sumcheck::{SelectorGroup, SelectorWeights};

fn base(i: usize) -> B {
    B::from_bits((i as u64 + 9).wrapping_mul(0xda94_2042_e4dd_58b5)).unwrap()
}

fn point(n: usize) -> Vec<Q> {
    (0..n)
        .map(|i| Q::new(base(i + 31), base(2 * i + 1)))
        .collect()
}

fn columns(n: usize) -> Vec<Mle<F2>> {
    (0..8)
        .map(|bit| {
            // The first 256 vertices contain every row pattern once.
            let values = (0usize..1 << n)
                .map(|i| {
                    let code = (i as u8).wrapping_mul(47) ^ base(i / 256).to_bits() as u8;
                    F2::from((code >> bit) & 1 != 0)
                })
                .collect();
            Mle::from_evaluations(values).unwrap()
        })
        .collect()
}

fn opening(table: &Mle<F2>, point: &[Q]) -> Q {
    let v = table
        .evaluations()
        .iter()
        .map(|&bit| if bool::from(bit) { Q::ONE } else { Q::ZERO })
        .collect();
    Mle::from_evaluations(v).unwrap().evaluate(point).unwrap()
}

#[test]
fn all_row_patterns_match_independent_dense_evaluations() {
    for n in [0, 1, 2, 3, 7, 8, 9, 12] {
        let bits = columns(n);
        let rows = SelectorGroup::new(&bits.iter().collect::<Vec<_>>()).unwrap();
        for r in [point(n), vec![Q::ZERO; n], vec![Q::ONE; n]] {
            let independent: Vec<_> = bits.iter().map(|t| opening(t, &r)).collect();
            assert_eq!(
                rows.openings(&r, SelectorWeights::Blocks).unwrap(),
                independent
            );
            assert_eq!(
                opening(rows.sum(), &r),
                independent.iter().fold(Q::ZERO, |s, &x| s + x)
            );
        }
    }
}

fn compare<const STOP: usize>(bits: &[Mle<F2>], r: &[Q]) {
    let n = r.len();
    let b = Mle::from_evaluations((0..1 << n).map(|i| base(i * i + 1)).collect()).unwrap();
    let e = Mle::from_evaluations(
        (0..1 << n)
            .map(|i| Q::new(base(i + 5), base(3 * i * i)))
            .collect(),
    )
    .unwrap();
    let mut t: Vec<_> = bits.iter().map(Table::Bit).collect();
    t.extend([Table::Base(&b), Table::Extension(&e)]);
    // Expand the original polynomial as eight separate cubic terms.
    let factors: Vec<_> = (0..8).map(|j| [j, 8, 9]).collect();
    let terms: Vec<_> = factors.iter().map(|ids| (Q::ONE, &ids[..])).collect();
    let c = Circuit::from_products(10, &terms).unwrap();
    let sum = initial_claim(&c, n, &t).unwrap();
    let mut oracle = Prover::reference(&c, n, &t).unwrap();
    let mut full = Verifier::new(&c, n, sum).unwrap();
    let mut compact = Verifier::new(&c, n, sum).unwrap();
    let rows = SelectorGroup::new(&bits.iter().collect::<Vec<_>>()).unwrap();
    let mut point = r.iter();
    let last = masked::<STOP>(rows.sum(), &b, &e, sum, |g| {
        assert_eq!(g, oracle.round_polynomial().unwrap());
        compact
            .receive_compressed(CompressedRound::encode(&g, 3).unwrap())
            .unwrap();
        full.receive_round(g).unwrap();
        let challenge = *point.next().unwrap();
        full.bind(challenge).unwrap();
        compact.bind(challenge).unwrap();
        oracle.bind(challenge).unwrap();
        assert_eq!(full.claim(), compact.claim());
        challenge
    });
    let terminal = full.finish().unwrap();
    assert_eq!(terminal, compact.finish().unwrap());
    assert_eq!(terminal.point, r);
    let mut values: Vec<_> = bits.iter().map(|t| opening(t, r)).collect();
    assert_eq!(rows.openings(r, SelectorWeights::Blocks).unwrap(), values);
    values.extend([b.evaluate_ext(r).unwrap(), e.evaluate(r).unwrap()]);
    assert_eq!(last, [opening(rows.sum(), r), values[8], values[9]]);
    assert_eq!(oracle.finish().unwrap(), values);
    terminal.check(&c, &values).unwrap();
}

#[test]
fn delayed_selector_matches_every_full_and_compact_round() {
    for n in [3, 4, 5, 7, 8, 11] {
        let mut bits = columns(n);
        let mut r = point(n);
        compare::<3>(&bits, &r);
        if n >= 4 {
            compare::<4>(&bits, &r);
        }
        r[0] = Q::ZERO;
        r[1] = Q::ONE;
        compare::<3>(&bits, &r);
        if n >= 4 {
            compare::<4>(&bits, &r);
        }
        // Pairwise cancellation leaves a zero selector but nonzero openings.
        for j in 0..4 {
            bits[2 * j + 1] = bits[2 * j].clone();
        }
        compare::<3>(&bits, &r);
        if n >= 4 {
            compare::<4>(&bits, &r);
        }
    }
}
