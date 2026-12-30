//! Cross-checks for shared and cancelled products, delayed masks and final pairs.

mod oracle;

use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{
    Batch, Circuit, Error, FormMode, FormProver, Gate::*, MaskDelay, MaskedProver, PackedBits,
    PackedSelectors, Prover, Source, StreamingProver, Table,
};
use oracle::{base, indexed, q, remaining, values};

#[test]
fn long_unsorted_runs_of_swapped_products_and_squares() {
    let n = 4;
    let columns: [_; 3] = core::array::from_fn(|id| {
        Mle::from_evaluations(
            (0..1 << n)
                .map(|i| base((i * i + 3 * i * id + id + 1) as u64))
                .collect(),
        )
        .unwrap()
    });
    let tables = columns.each_ref().map(Table::Base);
    let circuit = Circuit::new(
        3,
        vec![
            Input(0),
            Input(1),
            Input(0),
            Mul(0, 1),
            Mul(1, 2),
            Mul(0, 2),
        ],
        5,
    )
    .unwrap();
    let pairs = [[0, 1], [1, 0], [0, 0]];
    let sums = pairs.map(|[a, b]| remaining(&tables, n, &[], &|v| v[a] * v[b]));
    let claims: Vec<_> = (0..96).map(|i| (3 + i % 3, sums[i % 3])).collect();
    let batch = Batch::new(&circuit, n, &claims).unwrap();
    let point = [q(8, 3), Q::ONE, Q::ZERO, q(7, 11)];
    for cancel in [true, false] {
        let mut weights = vec![q(13, 5); 96];
        if !cancel {
            // Leave both canonical keys with a nonzero weight.
            weights[29] = q(4, 6);
            weights[90] = q(17, 2);
        }
        let terms: Vec<_> = weights
            .iter()
            .enumerate()
            .map(|(i, &w)| (w, &pairs[i % 3][..]))
            .collect();
        let product = batch.combine_products(&weights).unwrap();
        let mut p = product.prover(&tables).unwrap();
        let mut v = product.statement().verifier().unwrap();
        for (i, &r) in point.iter().enumerate() {
            let g = p.round_polynomial().unwrap();
            if cancel {
                assert!(g.coefficients().is_empty());
            }
            for x in [Q::ZERO, Q::ONE, q(1, 3)] {
                let mut prefix = point[..i].to_vec();
                prefix.push(x);
                assert_eq!(
                    g.evaluate(x),
                    remaining(&tables, n, &prefix, &|v| indexed(&terms, v))
                );
            }
            v.receive_round(g).unwrap();
            v.bind(r).unwrap();
            p.bind(r).unwrap();
        }
        let opened = values(&tables, &point);
        assert_eq!(p.finish().unwrap(), opened);
        let terminal = v.finish().unwrap();
        product.statement().check(&terminal, &opened).unwrap();
        // Even complete cancellation must retain the unused third opening.
        assert_eq!(
            product.statement().check(&terminal, &opened[..2]),
            Err(Error::InputCount)
        );
    }
}

#[test]
fn overlapping_materialized_forms_match_the_last_reconstructed_pairs() {
    let n = 5;
    let columns: [_; 4] = core::array::from_fn(|id| {
        Mle::from_evaluations(
            (0..1 << n)
                .map(|i| base(((5 * i + 2 * id + 7) * (id + i + 1)) as u64))
                .collect(),
        )
        .unwrap()
    });
    let tables = columns.each_ref().map(Table::Base);
    let sources = tables.map(Source::Dense);
    let c = Circuit::new(
        4,
        vec![
            Input(0),
            Input(1),
            Input(2),
            Add(0, 1),
            Mul(3, 3),
            Mul(4, 2),
        ],
        5,
    )
    .unwrap();
    let groups: [&[usize]; 3] = [&[0, 1], &[1, 0], &[2, 0, 0]];
    for last in [Q::ZERO, Q::ONE, q(7, 3)] {
        let point = [q(2, 1), q(0, 5), q(9, 17), q(3, 1), last];
        let (sum, mut forms) =
            FormProver::prepare(&c, &columns, groups, FormMode::Materialize).unwrap();
        let expression = |v: &[Q]| (v[0] + v[1]).square() * v[2];
        assert_eq!(sum, remaining(&tables, n, &[], &expression));
        let mut streaming =
            [n - 2, n - 1, n].map(|d| StreamingProver::new(&c, n, &sources, d).unwrap());
        for (i, &r) in point.iter().enumerate() {
            let g = forms.round_polynomial().unwrap();
            for x in [Q::ZERO, Q::ONE, q(0, 1), q(1, 1)] {
                let mut prefix = point[..i].to_vec();
                prefix.push(x);
                assert_eq!(g.evaluate(x), remaining(&tables, n, &prefix, &expression));
            }
            for p in &mut streaming {
                assert_eq!(p.round_polynomial().unwrap(), g);
                p.bind(r).unwrap();
            }
            forms.bind(r).unwrap();
        }
        let opened = values(&tables, &point);
        assert_eq!(forms.finish().unwrap(), opened);
        for p in streaming {
            assert_eq!(p.finish().unwrap(), opened);
        }
    }
}

#[test]
fn packed_openings_match_masked_proofs_at_the_byte_bucket_threshold() {
    let n = 11;
    let len = 1 << n;
    let x = Mle::from_evaluations(
        (0..len)
            .map(|i| F2::from((i / 8) & (1 << (i % 8)) != 0))
            .collect(),
    )
    .unwrap();
    let y = Mle::from_evaluations(
        (0..len)
            .map(|i| F2::from((i / 8) & (1 << (7 - i % 8)) != 0))
            .collect(),
    )
    .unwrap();
    let packed = [PackedBits::pack(&x), PackedBits::pack(&y)];
    let selectors = PackedSelectors::new(&[&packed[0], &packed[1]]).unwrap();
    let b = Mle::from_evaluations((0..len).map(|i| base((i * 3 + 1) as u64)).collect()).unwrap();
    let c = Mle::from_evaluations((0..len).map(|i| q((i * i) as u64, i as u64)).collect()).unwrap();
    let reduced = [
        Table::Bit(selectors.sum()),
        Table::Base(&b),
        Table::Extension(&c),
    ];
    let graph = Circuit::from_products(3, &[(Q::ONE, &[0, 1, 2])]).unwrap();
    let mut point: Vec<_> = (0..n as u64).map(|i| q(7 * i + 1, 13 * i + 5)).collect();
    for fourth in [Q::ZERO, Q::ONE, q(13, 7)] {
        point[3] = fourth;
        let independent = values(&[Table::Bit(&x), Table::Bit(&y)], &point);
        assert_eq!(selectors.openings(&point).unwrap(), independent);
        let (_, mut p) = MaskedProver::prepare(selectors.sum(), &b, &c, MaskDelay::Four).unwrap();
        let mut reference = Prover::reference(&graph, n, &reduced).unwrap();
        for &r in &point {
            assert_eq!(
                p.round_polynomial().unwrap(),
                reference.round_polynomial().unwrap()
            );
            p.bind(r).unwrap();
            reference.bind(r).unwrap();
        }
        let opened = p.finish().unwrap();
        assert_eq!(opened[0], independent[0] + independent[1]);
        assert_eq!(opened, values(&reduced, &point));
    }
}
