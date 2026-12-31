//! Typed high-degree scans against original-vertex equality weights.

mod oracle;

use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{Circuit, CompressedRound, Error, Gate::*, Monomial, Prover, Table, Verifier};
use oracle::{base, indexed, q, remaining, values};

const MODES: [Monomial; 2] = [Monomial::Iterative, Monomial::Balanced];

fn verify(c: &Circuit<Q>, ids: &[usize], tables: &[Table<'_>], point: &[Q], workers: bool) {
    let n = point.len();
    let expr = |v: &[Q]| indexed(&[(Q::ONE, ids)], v);
    let sum = remaining(tables, n, &[], &expr);
    let openings = values(tables, point);
    let mut reference = Prover::reference(c, n, tables).unwrap();
    let mut messages = Vec::new();
    for (round, &r) in point.iter().enumerate() {
        let g = reference.round_polynomial().unwrap();
        assert!(g.degree().is_none_or(|d| d <= ids.len()));
        // Distinct polynomial-basis words identify all coefficients.
        for j in 0..=ids.len() {
            let x = q(j as u64, 0);
            let mut prefix = point[..round].to_vec();
            prefix.push(x);
            assert_eq!(g.evaluate(x), remaining(tables, n, &prefix, &expr));
        }
        messages.push(g);
        reference.bind(r).unwrap();
    }
    assert_eq!(reference.finish().unwrap(), openings);
    for mode in MODES {
        let (actual, prepared) = Prover::prepare_monomial(c, n, tables, mode).unwrap();
        assert_eq!(actual, sum);
        for mut p in [
            prepared,
            Prover::monomial(c, n, tables, None, mode).unwrap(),
            Prover::monomial(c, n, tables, Some(sum), mode).unwrap(),
        ] {
            if workers {
                #[cfg(feature = "parallel")]
                {
                    p = p.with_worker_cutoff(3, 1).unwrap();
                }
                #[cfg(not(feature = "parallel"))]
                unreachable!();
            }
            let mut v = Verifier::new(c, n, sum).unwrap();
            for (round, (&r, expected)) in point.iter().zip(&messages).enumerate() {
                assert_eq!(p.bind(r), Err(Error::MissingRound));
                let g = p.round_polynomial().unwrap();
                assert_eq!(&g, expected);
                assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
                v.receive_compressed(CompressedRound::encode(&g, ids.len()).unwrap())
                    .unwrap();
                v.bind(r).unwrap();
                assert_eq!(v.claim(), remaining(tables, n, &point[..=round], &expr));
                p.bind(r).unwrap();
            }
            assert_eq!(p.round_polynomial(), Err(Error::Finished));
            assert_eq!(p.bind(Q::ONE), Err(Error::Finished));
            assert_eq!(p.finish().unwrap(), openings);
            v.finish().unwrap().check(c, &openings).unwrap();
        }
    }
}

#[test]
fn every_degree_repeats_odd_splits_and_unused_columns() {
    let point = [q(4, 5), Q::ZERO, Q::ONE];
    for n in [0, 1, 3] {
        let columns = [3u64, 5, 7, 9, 11].map(|j| {
            Mle::from_evaluations(
                (0..1u64 << n)
                    .map(|i| base((i + j).wrapping_mul(0xda94_2042_e4dd_58b5)))
                    .collect(),
            )
            .unwrap()
        });
        let wide = [3u64, 5, 7, 9, 11].map(|j| {
            Mle::from_evaluations(
                (0..1u64 << n)
                    .map(|i| q((i + j).rotate_left(61), (j * j + i).rotate_left(59)))
                    .collect(),
            )
            .unwrap()
        });
        for d in 4..=16 {
            let ids: Vec<_> = (0..d).map(|i| (3 * i + 1) % 4).collect();
            let c = Circuit::from_products(5, &[(Q::ONE, &ids)]).unwrap();
            verify(
                &c,
                &ids,
                &columns.each_ref().map(Table::Base),
                &point[..n],
                false,
            );
            verify(
                &c,
                &ids,
                &wide.each_ref().map(Table::Extension),
                &point[..n],
                false,
            );
        }
    }
}

#[test]
fn shared_subtree_and_zero_factor_with_unreachable_tail() {
    // (B A) ((B A) C), with a designated non-final output.
    let c = Circuit::new(
        4,
        vec![
            Input(0),
            Input(1),
            Input(2),
            Mul(1, 0),
            Mul(3, 2),
            Mul(3, 4),
            Add(5, 2),
        ],
        5,
    )
    .unwrap();
    let cols = [0u64, 1, 2, 3]
        .map(|j| Mle::from_evaluations((0..8).map(|i| base(j * (i + 5))).collect()).unwrap());
    let [a, b, z, u] = cols.each_ref().map(Table::Base);
    let r = [q(1, 2), q(2, 7), q(0, 1)];
    for tables in [[b, z, u, a], [a, b, z, u]] {
        verify(&c, &[1, 0, 1, 0, 2], &tables, &r, false);
        #[cfg(feature = "parallel")]
        verify(&c, &[1, 0, 1, 0, 2], &tables, &r, true);
    }
}

#[test]
fn rejects_other_shapes_layouts_and_long_constant_chains() {
    let b = Mle::from_evaluations(vec![base(5), base(7)]).unwrap();
    let e = Mle::from_evaluations(vec![Q::ZERO, Q::ONE]).unwrap();
    let t = Mle::from_evaluations(vec![F2::ZERO, F2::ONE]).unwrap();
    let tables = [Table::Base(&b); 2];
    let c = Circuit::from_products(2, &[(Q::ONE, &[0; 4])]).unwrap();
    for mode in MODES {
        for other in [Table::Bit(&t), Table::Extension(&e)] {
            let inputs = [tables[0], other];
            assert!(matches!(
                Prover::monomial(&c, 1, &inputs, None, mode),
                Err(Error::InvalidInput)
            ));
        }
        assert!(matches!(
            Prover::monomial(&c, 1, &[Table::Bit(&t); 2], None, mode),
            Err(Error::InvalidInput)
        ));
        assert!(matches!(
            Prover::prepare_monomial(&c, 0, &tables, mode),
            Err(Error::Dimension)
        ));
        assert!(matches!(
            Prover::prepare_monomial(&c, 1, &tables[..1], mode),
            Err(Error::InputCount)
        ));
        assert!(matches!(
            Prover::prepare_monomial(&c, usize::MAX, &tables, mode),
            Err(Error::ResourceLimit)
        ));
        let (_, p) = Prover::prepare_monomial(&c, 1, &tables, mode).unwrap();
        assert_eq!(p.finish(), Err(Error::Incomplete));
    }
    let mut gates = vec![Input(0), Constant(Q::ONE), Mul(0, 0), Mul(2, 2)];
    gates.extend((3..16_387).map(|i| Mul(i, 1)));
    for c in [
        Circuit::from_products(2, &[(Q::ONE, &[0; 3])]).unwrap(),
        Circuit::from_products(2, &[(Q::ONE, &[0; 17])]).unwrap(),
        Circuit::from_products(2, &[(q(0, 1), &[0; 4])]).unwrap(),
        Circuit::new(2, vec![Input(0), Add(0, 0), Mul(1, 0), Mul(2, 2)], 3).unwrap(),
        Circuit::new(2, gates, 16_387).unwrap(),
    ] {
        for mode in MODES {
            assert!(matches!(
                Prover::prepare_monomial(&c, 1, &tables, mode),
                Err(Error::InvalidGate)
            ));
        }
    }
}
