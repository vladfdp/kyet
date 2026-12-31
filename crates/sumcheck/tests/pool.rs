//! Persistent workers preserve every message and ordered original opening.
#![cfg(feature = "parallel")]

mod oracle;

use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{Circuit, Direct, Error, Prover, Table};
use oracle::{base, indexed, q, remaining, values};

#[test]
fn shard_local_claims_and_join_order_match_independent_equality_weights() {
    let point = [q(23, 7), Q::ONE, Q::ZERO, q(1, 1), q(0, 5), q(79, 2)];
    let n = point.len();
    let bits = Mle::from_evaluations((0..64).map(|i| F2::from(i % 3 == 1)).collect()).unwrap();
    let first = Mle::from_evaluations((0..64u64).map(|i| base((i + 13).rotate_left(61))).collect())
        .unwrap();
    let ext = Mle::from_evaluations(
        (0..64u64)
            .map(|i| q((i + 3).rotate_left(57), i * i + 2))
            .collect(),
    )
    .unwrap();
    let t = [
        Table::Bit(&bits),
        Table::Base(&first),
        Table::Extension(&ext),
        Table::Base(&first),
    ];
    let openings = values(&t, &point);
    type Term<'a> = (Q, &'a [usize]);
    let shapes: &[&[Term<'_>]] = &[
        &[(Q::ONE, &[1, 1])],
        &[(Q::ONE, &[0, 1])],
        &[(Q::ONE, &[3, 0, 2])],
        &[(q(7, 3), &[2, 1, 0]), (q(1, 2), &[])],
        &[(Q::ONE, &[0, 1]), (q(33, 2), &[1, 1, 1, 2])],
        &[(Q::ONE, &[1]), (Q::ONE, &[3])],
        &[(q(3, 11), &[])],
    ];
    for &terms in shapes {
        let c = Circuit::from_products(t.len(), terms).unwrap();
        let expression = |v: &[Q]| indexed(terms, v);
        let sum = remaining(&t, n, &[], &expression);
        let mut reference = Prover::reference(&c, n, &t).unwrap();
        let mut expected = Vec::new();
        for (i, &r) in point.iter().enumerate() {
            let g = reference.round_polynomial().unwrap();
            assert!(g.degree().is_none_or(|d| d <= c.degree_bound()));
            for j in 0..=c.degree_bound() {
                let x = q(j as u64, 13);
                let mut prefix = point[..i].to_vec();
                prefix.push(x);
                assert_eq!(g.evaluate(x), remaining(&t, n, &prefix, &expression));
            }
            reference.bind(r).unwrap();
            expected.push(g);
        }
        assert_eq!(reference.finish().unwrap(), openings);
        for (mode, threads, min_pairs) in [
            (Direct::Scalar, 1, 1),
            (Direct::Scalar, 3, 1),
            (Direct::Deferred, 4, 3),
            (Direct::Simd, 4, 1),
            (Direct::Simd, 16, 1),
            (Direct::Simd, 4, usize::MAX),
        ] {
            let (actual, mut p) =
                Prover::prepare_pooled(&c, n, &t, mode, threads, min_pairs).unwrap();
            assert_eq!(actual, sum);
            for (&r, g) in point.iter().zip(&expected) {
                assert_eq!(p.bind(r), Err(Error::MissingRound));
                assert_eq!(&p.round_polynomial().unwrap(), g);
                assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
                p.bind(r).unwrap();
            }
            assert_eq!(p.round_polynomial(), Err(Error::Finished));
            assert_eq!(p.bind(Q::ONE), Err(Error::Finished));
            assert_eq!(p.finish().unwrap(), openings);
        }
    }
}

#[test]
fn early_exit_joins_workers_between_messages_and_challenges() {
    let x = Mle::from_evaluations(vec![Q::ONE; 64]).unwrap();
    let c = Circuit::from_products(1, &[(Q::ONE, &[0, 0])]).unwrap();
    let t = [Table::Extension(&x)];
    for pending in [false, true] {
        let (_, mut p) = Prover::prepare_pooled(&c, 6, &t, Direct::Simd, 4, 1).unwrap();
        p.round_polynomial().unwrap();
        p.bind(q(17, 7)).unwrap();
        if pending {
            p.round_polynomial().unwrap();
        }
        assert_eq!(p.finish(), Err(Error::Incomplete));
    }
}

#[test]
fn invalid_limits_and_input_free_circuits() {
    let c = Circuit::from_products(0, &[(Q::ONE, &[])]).unwrap();
    for (count, cutoff) in [(0, 1), (17, 1), (4, 0)] {
        assert!(matches!(
            Prover::prepare_pooled(&c, 0, &[], Direct::Simd, count, cutoff),
            Err(Error::ResourceLimit)
        ));
    }
    for n in [0, 1, usize::BITS as usize - 1] {
        let (sum, mut p) = Prover::prepare_pooled(&c, n, &[], Direct::Simd, 16, 1).unwrap();
        assert_eq!(sum, if n == 0 { Q::ONE } else { Q::ZERO });
        for i in 0..n {
            let g = p.round_polynomial().unwrap();
            assert_eq!(
                g.coefficients(),
                if i + 1 == n { &[Q::ONE][..] } else { &[] }
            );
            p.bind(Q::ONE).unwrap();
        }
        assert!(p.finish().unwrap().is_empty());
    }
}

#[test]
fn no_fold_preserves_heterogeneous_openings_in_order() {
    let a = Mle::from_evaluations(vec![F2::from(true)]).unwrap();
    let b = Mle::from_evaluations(vec![base(27)]).unwrap();
    let e = Mle::from_evaluations(vec![q(2, 7)]).unwrap();
    let t = [Table::Bit(&a), Table::Base(&b), Table::Extension(&e)];
    let c = Circuit::from_products(3, &[(Q::ONE, &[0, 1, 2])]).unwrap();
    let (sum, mut p) = Prover::prepare_pooled(&c, 0, &t, Direct::Simd, 4, 1).unwrap();
    assert_eq!(sum, q(27, 0) * q(2, 7));
    assert_eq!(p.round_polynomial(), Err(Error::Finished));
    assert_eq!(p.bind(Q::ONE), Err(Error::Finished));
    assert_eq!(p.finish().unwrap(), [Q::ONE, q(27, 0), q(2, 7)]);
}
