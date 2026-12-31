//! Slice dispatch against the pinned full-convolution prover and independent openings.

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{Circuit, Direct, Error, Gate::*, Prover, Table, Verifier, initial_claim};

const MODES: [Direct; 3] = [Direct::Scalar, Direct::Deferred, Direct::Simd];
const Z: Q = Q::ZERO;
const O: Q = Q::ONE;
const Y: Q = Q::new(B::ZERO, B::ONE);

fn check(c: &Circuit<Q>, tables: &[Table<'_>], point: &[Q]) {
    let n = point.len();
    let sum = initial_claim(c, n, tables).unwrap();
    let mut reference = Prover::reference(c, n, tables).unwrap();
    let mut messages = Vec::new();
    let mut v = Verifier::new(c, n, sum).unwrap();
    for &r in point {
        let g = reference.round_polynomial().unwrap();
        v.receive_round(g.clone()).unwrap();
        messages.push(g);
        v.bind(r).unwrap();
        reference.bind(r).unwrap();
    }
    let inputs: Vec<_> = tables
        .iter()
        .map(|t| {
            let lifted = (0..1 << n).map(|i| t.value(i)).collect();
            Mle::from_evaluations(lifted)
                .unwrap()
                .evaluate(point)
                .unwrap()
        })
        .collect();
    assert_eq!(reference.finish().unwrap(), inputs);
    v.finish().unwrap().check(c, &inputs).unwrap();

    for mode in MODES {
        let (actual, prepared) = Prover::prepare_direct(c, n, tables, mode).unwrap();
        assert_eq!(actual, sum);
        for mut p in [
            Prover::direct(c, n, tables, None, mode).unwrap(),
            Prover::direct(c, n, tables, Some(sum), mode).unwrap(),
            prepared,
        ] {
            for (&r, expected) in point.iter().zip(&messages) {
                assert_eq!(p.bind(r + O), Err(Error::MissingRound));
                assert_eq!(&p.round_polynomial().unwrap(), expected, "mode {mode:?}");
                assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
                p.bind(r).unwrap();
            }
            assert_eq!(p.bind(Z), Err(Error::Finished));
            assert_eq!(p.round_polynomial(), Err(Error::Finished));
            assert_eq!(p.finish().unwrap(), inputs);
        }
    }
}

#[test]
fn all_fields_orders_and_repeated_factors() {
    let mut seed = 0xfe12_54d3_08bb_7c46u64;
    let mut word = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        B::from_bits(seed).unwrap()
    };
    let point = [Q::new(word(), word()), Y, O, Z, Y + O];
    let entries = 1 << point.len();
    let bits = Mle::from_evaluations((0..entries).map(|i| F2::from(i % 3 == 2)).collect()).unwrap();
    let base: [_; 3] = core::array::from_fn(|_| {
        Mle::from_evaluations((0..entries).map(|_| word()).collect()).unwrap()
    });
    let ext: [_; 3] = core::array::from_fn(|_| {
        Mle::from_evaluations((0..entries).map(|_| Q::new(word(), word())).collect()).unwrap()
    });
    let gates = vec![
        Input(2),
        Input(0),
        Input(1),
        Mul(0, 1),
        Mul(3, 2),
        Mul(2, 3),
        Mul(0, 0),
        Mul(6, 0),
        Add(4, 3),
        Constant(Y),
        Mul(3, 9),
        Add(5, 5),
    ];
    for code in 0..27 {
        let tables: [_; 3] = core::array::from_fn(|i| match code / 3usize.pow(i as u32) % 3 {
            0 => Table::Bit(&bits),
            1 => Table::Base(&base[i]),
            _ => Table::Extension(&ext[i]),
        });
        // The root may be an earlier gate or a graph that requires fallback.
        for root in [3, 4, 5, 6, 7, 8, 10, 11] {
            let c = Circuit::new(3, gates.clone(), root).unwrap();
            check(&c, &tables, &point);
        }
    }
}

#[test]
fn small_lengths_and_equal_columns() {
    let high = B::from_bits(1 << 63).unwrap();
    let t = Q::new(high, B::ONE);
    let point = [Z, O, t];
    for n in 0..=point.len() {
        let count = 1 << n;
        let x = Mle::from_evaluations(vec![high; count]).unwrap();
        let y = Mle::from_evaluations([Y, t, Z, O, t, t, O, Z][..count].to_vec()).unwrap();
        for table in [Table::Base(&x), Table::Extension(&y)] {
            let tables = [table; 3];
            for degree in 2..=3 {
                let c = Circuit::from_products(3, &[(O, &[0, 1, 2][..degree])]).unwrap();
                check(&c, &tables, &point[..n]);
            }
        }
    }
}

#[test]
fn construction_checks_shapes_before_dispatch() {
    let c = Circuit::from_products(2, &[(O, &[0, 1])]).unwrap();
    let a = Mle::from_evaluations(vec![Z, O]).unwrap();
    let tables = [Table::Extension(&a); 2];
    for mode in MODES {
        assert!(matches!(
            Prover::direct(&c, 1, &tables[..1], None, mode),
            Err(Error::InputCount)
        ));
        assert!(matches!(
            Prover::prepare_direct(&c, 0, &tables, mode),
            Err(Error::Dimension)
        ));
        assert!(matches!(
            Prover::prepare_direct(&c, usize::MAX, &tables, mode),
            Err(Error::ResourceLimit)
        ));
    }
}
