//! Exact cubic identity, ordinary powers and original input openings.

use kyet_field::{Binary64 as B, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{
    Circuit, Error, FormMode, FormProver, Gate::*, Prover, Table, Verifier, initial_claim,
};

const MODES: [FormMode; 2] = [FormMode::Materialize, FormMode::Recompute];
const Y: Q = Q::new(B::ZERO, B::ONE);
const O: Q = Q::ONE;
const Z: Q = Q::ZERO;

fn verify(c: &Circuit<Q>, groups: [&[usize]; 3]) {
    let point = [Y, O, Z, O + Y];
    for n in 0..=point.len() {
        let columns: Vec<_> = (0..c.input_count())
            .map(|k| {
                let values = (0..1u64 << n)
                    .map(|i| {
                        B::from_bits(
                            ((k as u64 + 1) * (i + 11)).rotate_left((k as u32 + i as u32) * 7),
                        )
                        .unwrap()
                    })
                    .collect();
                Mle::from_evaluations(values).unwrap()
            })
            .collect();
        let tables: Vec<_> = columns.iter().map(Table::Base).collect();
        let sum = initial_claim(c, n, &tables).unwrap();
        let mut reference = Prover::reference(c, n, &tables).unwrap();
        let mut messages = Vec::new();
        let mut v = Verifier::new(c, n, sum).unwrap();
        for &r in &point[..n] {
            let g = reference.round_polynomial().unwrap();
            v.receive_round(g.clone()).unwrap();
            messages.push(g);
            reference.bind(r).unwrap();
            v.bind(r).unwrap();
        }
        let openings: Vec<Q> = columns
            .iter()
            .map(|t| t.evaluate_ext(&point[..n]).unwrap())
            .collect();
        assert_eq!(reference.finish().unwrap(), openings);
        v.finish().unwrap().check(c, &openings).unwrap();
        for mode in MODES {
            for hint in [None, Some(sum)] {
                let mut p = FormProver::new(c, &columns, groups, mode, hint).unwrap();
                for (&r, expected) in point.iter().zip(&messages) {
                    assert_eq!(p.bind(r + O), Err(Error::MissingRound));
                    assert_eq!(&p.round_polynomial().unwrap(), expected);
                    assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
                    p.bind(r).unwrap();
                }
                assert_eq!(p.bind(Y), Err(Error::Finished));
                assert_eq!(p.round_polynomial(), Err(Error::Finished));
                assert_eq!(p.finish().unwrap(), openings);
            }
        }
    }
}

#[test]
fn shared_expanded_and_factored_keep_unused_openings() {
    let groups: [&[usize]; 3] = [&[0, 1], &[2, 3], &[4, 5]];
    let mut gates: Vec<_> = (0..7).map(Input).collect();
    gates.extend([
        Add(0, 1),
        Add(2, 3),
        Add(4, 5),
        Mul(7, 8),
        Mul(9, 10),
        Mul(4, 10),
        Mul(5, 10),
        Add(12, 13),
        Mul(14, 14),
    ]);
    for root in [11, 14] {
        verify(&Circuit::new(7, gates.clone(), root).unwrap(), groups);
    }
    let terms: Vec<_> = (0..8)
        .map(|i| [i & 1, 2 + ((i >> 1) & 1), 4 + (i >> 2)])
        .collect();
    let weighted: Vec<_> = terms.iter().map(|t| (O, &t[..])).collect();
    verify(&Circuit::from_products(7, &weighted).unwrap(), groups);
}

#[test]
fn repeated_ids_multiplicity_and_weighted_cancellation() {
    // (A+B)² B = A² B + B³. The crossed products cancel formally.
    let c = Circuit::from_products(2, &[(Y, &[0, 0, 1]), (O + Y, &[1, 0, 0]), (O, &[1, 1, 1])])
        .unwrap();
    verify(&c, [&[0, 1], &[0, 1], &[1]]);
    // The third factor is zero, even off the cube.
    let c = Circuit::from_products(2, &[(O, &[0, 0, 1]), (O, &[0, 0, 1])]).unwrap();
    verify(&c, [&[0], &[1], &[0, 0]]);
}

#[test]
fn boolean_aliases_are_different_formal_products() {
    let x = Mle::from_evaluations(vec![B::ZERO, B::ONE]).unwrap();
    let columns = [x.clone(), x];
    let wrong = Circuit::from_products(2, &[(O, &[0, 1, 1])]).unwrap();
    let scaled = Circuit::from_products(2, &[(Y, &[0, 0, 1])]).unwrap();
    let expected: [&[usize]; 3] = [&[0], &[0], &[1]];
    for mode in MODES {
        for c in [&wrong, &scaled] {
            assert!(matches!(
                FormProver::new(c, &columns, expected, mode, None),
                Err(Error::Expression)
            ));
        }
        let empty: [&[usize]; 3] = [&[], &[0], &[1]];
        assert!(matches!(
            FormProver::new(&wrong, &columns, empty, mode, None),
            Err(Error::Expression)
        ));
        let bad: [&[usize]; 3] = [&[2], &[0], &[1]];
        assert!(matches!(
            FormProver::new(&wrong, &columns, bad, mode, None),
            Err(Error::InvalidInput)
        ));
        assert!(matches!(
            FormProver::new(&wrong, &columns[..1], expected, mode, None),
            Err(Error::InputCount)
        ));
        let mismatch = [
            columns[0].clone(),
            Mle::from_evaluations(vec![B::ONE]).unwrap(),
        ];
        assert!(matches!(
            FormProver::new(&wrong, &mismatch, expected, mode, None),
            Err(Error::Dimension)
        ));
    }
}

#[test]
fn shared_work_is_bounded_and_dead_gates_are_skipped() {
    let x = Mle::from_evaluations(vec![B::ZERO, B::ONE]).unwrap();
    let columns = [x];
    let groups: [&[usize]; 3] = [&[0], &[0], &[0]];
    let mut gates = vec![Input(0), Mul(0, 0), Mul(1, 0)];
    gates.extend((2..42).map(|i| Add(i, i)));
    gates.push(Mul(1, 0));
    let live = Circuit::new(1, gates.clone(), 42).unwrap();
    let dead = Circuit::new(1, gates, 43).unwrap();
    for mode in MODES {
        assert!(matches!(
            FormProver::new(&live, &columns, groups, mode, None),
            Err(Error::ResourceLimit)
        ));
        let p = FormProver::new(&dead, &columns, groups, mode, None).unwrap();
        assert_eq!(p.finish(), Err(Error::Incomplete));
        let many = [0; 128];
        assert!(matches!(
            FormProver::new(&dead, &columns, [&many, &many, &many], mode, None),
            Err(Error::ResourceLimit)
        ));
    }
}
