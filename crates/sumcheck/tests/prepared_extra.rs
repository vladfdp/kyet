//! Prepared messages are available before delivery but cannot accept a challenge yet.

mod oracle;

use kyet_field::{Binary64 as B, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, equality_hypercube};
use kyet_sumcheck::{
    Circuit, CompressedRound, EqualityMode, EqualityProver, Error, FormMode, FormProver, Prover,
    Table, Verifier,
};
use oracle::{base, indexed, q, remaining, values};

const Z: Q = Q::ZERO;
const O: Q = Q::ONE;

// Exercise both structured types and dense preparation through their public APIs.
macro_rules! check_prepared {
    ($candidate:expr, $circuit:expr, $tables:expr, $point:expr, $expected:expr) => {{
        let (sum, mut p) = $candidate.unwrap();
        assert_eq!(sum, $expected);
        let point: &[Q] = $point;
        let mut reference = Prover::reference($circuit, point.len(), $tables).unwrap();
        let mut verifier = Verifier::new($circuit, point.len(), $expected).unwrap();
        for &r in point {
            assert_eq!(p.bind(r + O), Err(Error::MissingRound));
            let g = p.round_polynomial().unwrap();
            assert_eq!(g, reference.round_polynomial().unwrap());
            assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
            let packet = CompressedRound::encode(&g, 3).unwrap();
            verifier.receive_compressed(packet).unwrap();
            verifier.bind(r).unwrap();
            reference.bind(r).unwrap();
            p.bind(r).unwrap();
        }
        assert_eq!(p.bind(O), Err(Error::Finished));
        assert_eq!(p.round_polynomial(), Err(Error::Finished));
        let openings = values($tables, point);
        assert_eq!(p.finish().unwrap(), openings);
        verifier
            .finish()
            .unwrap()
            .check($circuit, &openings)
            .unwrap();
    }};
}

#[test]
fn equality_handles_empty_zero_and_cancelled_prefixes() {
    let c = Circuit::from_products(3, &[(O, &[0, 1, 2])]).unwrap();
    let y = q(0, 1);
    let point = [y, O, Z, O + y, y];
    for n in [0, 1, 2, 3, 5] {
        let r = &point[..n];
        let a = Mle::from_evaluations((0..1u64 << n).map(|i| q(5 + i, 3 * i)).collect()).unwrap();
        for cancel in [false, true] {
            let mut z = vec![y; n];
            if cancel && n > 0 {
                z[n / 2] = O + r[n / 2];
            }
            let eq = Mle::from_evaluations(equality_hypercube(&z).unwrap()).unwrap();
            let zero = Mle::from_evaluations(vec![Z; 1 << n]).unwrap();
            for b in [&a, &zero] {
                let t = [&a, b, &eq].map(Table::Extension);
                let sum = remaining(&t, n, &[], &|v| v[0] * v[1] * v[2]);
                check_prepared!(Prover::prepare(&c, n, &t), &c, &t, r, sum);
                for mode in [EqualityMode::Split, EqualityMode::Stream] {
                    check_prepared!(EqualityProver::prepare(&a, b, &z, mode), &c, &t, r, sum);
                }
            }
        }
    }
}

#[test]
fn forms_keep_ordinary_powers_and_unused_inputs() {
    // (A + B)² B, with one unused column and constant or varying rows.
    let terms: [(Q, &[usize]); 2] = [(O, &[0, 0, 1]), (O, &[1, 1, 1])];
    let c = Circuit::from_products(3, &terms).unwrap();
    let groups: [&[usize]; 3] = [&[0, 1], &[0, 1], &[1]];
    let point = [q(4, 9), Z, O, q(0, 1), q(2, 3)];
    for n in [0, 1, 2, 3, 5] {
        for step in [0u64, 1] {
            let columns = [3u64, 5, 7].map(|j| {
                Mle::from_evaluations((0..1u64 << n).map(|i| base(j + step * i)).collect()).unwrap()
            });
            let t = columns.each_ref().map(Table::Base);
            let sum = remaining(&t, n, &[], &|v| indexed(&terms, v));
            check_prepared!(Prover::prepare(&c, n, &t), &c, &t, &point[..n], sum);
            for mode in [FormMode::Materialize, FormMode::Recompute] {
                check_prepared!(
                    FormProver::prepare(&c, &columns, groups, mode),
                    &c,
                    &t,
                    &point[..n],
                    sum
                );
            }
        }
    }
}

#[test]
fn preparation_checks_shape_expression_and_completion() {
    let a = Mle::from_evaluations(vec![Z, O]).unwrap();
    for mode in [EqualityMode::Split, EqualityMode::Stream] {
        assert!(matches!(
            EqualityProver::prepare(&a, &a, &[], mode),
            Err(Error::Dimension)
        ));
        let (_, p) = EqualityProver::prepare(&a, &a, &[O], mode).unwrap();
        assert_eq!(p.finish(), Err(Error::Incomplete));
    }
    let columns = [Mle::from_evaluations(vec![B::ZERO, B::ONE]).unwrap()];
    let c = Circuit::from_products(1, &[(O, &[0, 0, 0])]).unwrap();
    for mode in [FormMode::Materialize, FormMode::Recompute] {
        assert!(matches!(
            FormProver::prepare(&c, &columns, [&[0, 0], &[0], &[0]], mode),
            Err(Error::Expression)
        ));
        let (_, p) = FormProver::prepare(&c, &columns, [&[0], &[0], &[0]], mode).unwrap();
        assert_eq!(p.finish(), Err(Error::Incomplete));
    }
}
