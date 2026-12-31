//! Explicit typed scans, including uneven SIMD blocks and the serial tail.
#![cfg(feature = "parallel")]

mod oracle;

use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{
    Circuit, CompressedRound, Direct, Error, Gate, Monomial, Prover, Table, Verifier,
};
use oracle::{base, indexed, q, remaining, values};

fn compare(c: &Circuit<Q>, t: &[Table<'_>], ids: &[usize], scale: Q) {
    let point = [q(23, 7), Q::ONE, Q::ZERO, q(1, 1)];
    let n = point.len();
    let expr = |v: &[Q]| indexed(&[(scale, ids)], v);
    let sum = remaining(t, n, &[], &expr);
    let openings = values(t, &point);
    let mut baseline = Prover::reference(c, n, t).unwrap();
    let mut expected = Vec::new();
    for (i, &r) in point.iter().enumerate() {
        let g = baseline.round_polynomial().unwrap();
        assert!(g.degree().is_none_or(|d| d <= ids.len()));
        // Identify the polynomial at degree+1 distinct field points.
        for j in 0..=ids.len() {
            let x = q(j as u64, 0);
            let mut prefix = point[..i].to_vec();
            prefix.push(x);
            assert_eq!(g.evaluate(x), remaining(t, n, &prefix, &expr));
        }
        baseline.bind(r).unwrap();
        expected.push(g);
    }
    assert_eq!(baseline.finish().unwrap(), openings);
    // Four SIMD blocks split 2/1/1. Even counts detect using the public
    // sum once per worker instead of once for the recovered coefficient.
    for (mode, threads) in [
        (Direct::Scalar, 2),
        (Direct::Deferred, 3),
        (Direct::Simd, 3),
        (Direct::Simd, 2),
    ] {
        let (actual, prepared) =
            Prover::prepare_direct_parallel(c, n, t, mode, threads, 1).unwrap();
        assert_eq!(actual, sum);
        let hinted = Prover::direct(c, n, t, Some(sum), mode)
            .unwrap()
            .with_direct_workers(threads, 1)
            .unwrap();
        for mut p in [prepared, hinted] {
            let mut v = Verifier::new(c, n, sum).unwrap();
            for (&r, g) in point.iter().zip(&expected) {
                assert_eq!(p.bind(r), Err(Error::MissingRound));
                let sent = p.round_polynomial().unwrap();
                assert_eq!(&sent, g);
                assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
                v.receive_compressed(CompressedRound::encode(&sent, c.degree_bound()).unwrap())
                    .unwrap();
                v.bind(r).unwrap();
                p.bind(r).unwrap();
            }
            assert_eq!(p.round_polynomial(), Err(Error::Finished));
            assert_eq!(p.finish().unwrap(), openings);
            v.finish().unwrap().check(c, &openings).unwrap();
        }
    }
}

#[test]
fn typed_workers_mixed_columns_repeated_inputs_and_fallbacks() {
    let bits = Mle::from_evaluations((0..16).map(|i| F2::from(i % 3 == 1)).collect()).unwrap();
    let first = Mle::from_evaluations((0..16u64).map(|i| base((i + 13).rotate_left(61))).collect())
        .unwrap();
    let second = Mle::from_evaluations((0..16u64).map(|i| base(i * i + 5)).collect()).unwrap();
    let ext = Mle::from_evaluations(
        (0..16u64)
            .map(|i| q((i + 3).rotate_left(57), i * i + 2))
            .collect(),
    )
    .unwrap();
    let f = Table::Bit(&bits);
    let a = Table::Base(&first);
    let b = Table::Base(&second);
    let e = Table::Extension(&ext);
    let one = Q::ONE;
    for (t, ids, scale) in [
        ([a, b, e], &[0, 1][..], one),
        ([a, e, b], &[1, 0], one),
        ([a, e, b], &[1, 1], one),
        ([a, b, e], &[0, 1, 1], one),
        ([a, b, e], &[2, 1, 0], one),
        ([a, b, e], &[2, 2, 0], one),
        ([a, b, e], &[2, 2, 2], one),
        ([f, a, b], &[2, 1, 0], one),
        ([f, a, e], &[1, 2, 0], one),
        ([f, a, e], &[2, 0, 2], one),
        // Unsupported first layouts and scaled product selection.
        ([f, a, e], &[0, 1], one),
        ([f, b, e], &[0, 0, 2], one),
        ([f, a, e], &[1, 0, 2], q(2, 7)),
    ] {
        let c = Circuit::from_products(t.len(), &[(scale, ids)]).unwrap();
        compare(&c, &t, ids, scale);
    }
}

#[test]
fn explicit_selection_and_pending_messages_survive_worker_changes() {
    let x = Mle::from_evaluations(vec![Q::ZERO, Q::ONE, Q::ONE, Q::ONE]).unwrap();
    let t = [Table::Extension(&x)];
    let c = Circuit::from_products(1, &[(Q::ONE, &[0, 0])]).unwrap();
    let (_, mut p) = Prover::prepare_direct(&c, 2, &t, Direct::Deferred).unwrap();
    p = p.with_direct_workers(2, 1).unwrap();
    let mut reference = Prover::reference(&c, 2, &t).unwrap();
    for r in [q(7, 3), Q::ONE] {
        assert_eq!(p.bind(r), Err(Error::MissingRound));
        assert_eq!(
            p.round_polynomial().unwrap(),
            reference.round_polynomial().unwrap()
        );
        p = p.with_workers(1).unwrap();
        assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
        p = p.with_direct_workers(3, usize::MAX).unwrap();
        p.bind(r).unwrap();
        reference.bind(r).unwrap();
    }
    assert_eq!(p.finish().unwrap(), reference.finish().unwrap());
    for (count, cutoff) in [(0, 1), (17, 1), (usize::MAX, 1), (3, 0)] {
        assert!(matches!(
            Prover::prepare_direct_parallel(&c, 2, &t, Direct::Scalar, count, cutoff),
            Err(Error::ResourceLimit)
        ));
    }
    assert!(matches!(
        Prover::new(&c, 2, &t).unwrap().with_direct_workers(1, 1),
        Err(Error::InvalidGate)
    ));
    let quartic = Circuit::from_products(1, &[(Q::ONE, &[0; 4])]).unwrap();
    assert!(matches!(
        Prover::monomial(&quartic, 2, &t, None, Monomial::Balanced)
            .unwrap()
            .with_direct_workers(2, 1),
        Err(Error::InvalidGate)
    ));
    // Eligible targets may choose automatic SIMD here. Use with_workers
    // for automatic selection. Only explicit provers accept with_direct_workers.
    let x = Mle::from_evaluations(vec![base(3); 256]).unwrap();
    let t = [Table::Base(&x)];
    assert!(matches!(
        Prover::new(&c, 8, &t).unwrap().with_direct_workers(3, 1),
        Err(Error::InvalidGate)
    ));
    assert!(
        Prover::direct(&c, 8, &t, None, Direct::Simd)
            .unwrap()
            .with_direct_workers(3, 1)
            .is_ok()
    );
}

#[test]
fn zero_variables_and_input_free_extreme_dimension_do_not_spawn() {
    let c = Circuit::new(0, vec![Gate::Constant(Q::ONE)], 0).unwrap();
    for n in [0, usize::BITS as usize - 1] {
        let (sum, mut p) =
            Prover::prepare_direct_parallel(&c, n, &[], Direct::Simd, 16, 1).unwrap();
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
