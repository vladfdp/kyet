//! Serial and scoped worker paths must agree on every full message.
#![cfg(feature = "parallel")]

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{
    Circuit, Error, Gate::*, Options, ProductKernel::*, Prover, Table, Verifier, initial_claim,
};

fn base(i: usize) -> B {
    B::from_bits((i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)).unwrap()
}

fn compare(c: &Circuit<Q>, tables: &[Table<'_>], mut p: Prover<'_>) {
    let n = tables[0].num_vars();
    let mut serial = Prover::reference(c, n, tables).unwrap();
    let mut v = Verifier::new(c, n, initial_claim(c, n, tables).unwrap()).unwrap();
    let point: Vec<_> = (0..n)
        .map(|i| match i {
            1 => Q::ZERO,
            2 => Q::ONE,
            _ => Q::new(base(2 * i + 1), base(2 * i + 2)),
        })
        .collect();
    for &r in &point {
        assert_eq!(p.bind(r), Err(Error::MissingRound));
        let g = p.round_polynomial().unwrap();
        assert_eq!(g, serial.round_polynomial().unwrap());
        assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
        v.receive_round(g).unwrap();
        v.bind(r).unwrap();
        p.bind(r).unwrap();
        serial.bind(r).unwrap();
    }
    assert_eq!(p.round_polynomial(), Err(Error::Finished));
    assert_eq!(p.bind(Q::ZERO), Err(Error::Finished));
    let openings: Vec<_> = tables
        .iter()
        .map(|t| {
            let wide = (0..1 << n).map(|i| t.value(i)).collect();
            Mle::from_evaluations(wide)
                .unwrap()
                .evaluate(&point)
                .unwrap()
        })
        .collect();
    assert_eq!(p.finish().unwrap(), openings);
    assert_eq!(serial.finish().unwrap(), openings);
    v.finish().unwrap().check(c, &openings).unwrap();
}

#[test]
fn uneven_ranges_and_even_worker_counts_share_only_the_final_claim() {
    let n = 5;
    let bits = Mle::from_evaluations((0..1 << n).map(|i| F2::from(i % 5 < 3)).collect()).unwrap();
    let base_column = Mle::from_evaluations((0..1 << n).map(|i| base(i + 3)).collect()).unwrap();
    let extension = Mle::from_evaluations(
        (0..1 << n)
            .map(|i| Q::new(base(i + 2), base(i * i)))
            .collect(),
    )
    .unwrap();
    let tables = [
        Table::Bit(&bits),
        Table::Base(&base_column),
        Table::Extension(&extension),
    ];
    let gates = vec![
        Input(0),
        Input(1),
        Input(2),
        Mul(1, 2),
        Mul(0, 3),
        Mul(4, 4),
        Add(5, 3),
        Add(4, 4),
        Constant(Q::ONE),
    ];
    let general = Options {
        prune: true,
        squares: true,
        ..Default::default()
    };
    let product = |kernel| Options {
        product: kernel,
        ..Default::default()
    };
    let cases = [
        (3, product(QuadraticThree)),
        (3, product(QuadraticClaim)),
        (4, product(CubicClaim)),
        (4, product(CubicAlpha)),
        (6, product(Interpolate)),
        (6, general),
        (6, Options::default()),
        (7, general),
        (8, general),
        (
            4,
            Options {
                native: true,
                product: CubicAlpha,
                ..Default::default()
            },
        ),
        (
            6,
            Options {
                fuse: true,
                ..general
            },
        ),
    ];
    for (root, options) in cases {
        let c = Circuit::new(3, gates.clone(), root).unwrap();
        let sum = initial_claim(&c, n, &tables).unwrap();
        for (threads, supplied) in [(2, Some(sum)), (3, None)] {
            let p = Prover::with_options(&c, n, &tables, options, supplied)
                .unwrap()
                .with_worker_cutoff(threads, 1)
                .unwrap();
            compare(&c, &tables, p);
        }
    }
}

#[test]
fn parallel_preparation_crosses_the_serial_cutoff() {
    // At 13 variables the first message has exactly two 2,048-pair jobs.
    let n = 13;
    let bits = Mle::from_evaluations((0..1 << n).map(|i| F2::from(i % 3 == 0)).collect()).unwrap();
    let b = Mle::from_evaluations((0..1 << n).map(base).collect()).unwrap();
    let tables = [Table::Bit(&bits), Table::Base(&b)];
    let c = Circuit::new(2, vec![Input(0), Input(1), Mul(0, 1), Add(1, 2)], 3).unwrap();
    let (sum, p) = Prover::prepare_parallel(&c, n, &tables, 4).unwrap();
    assert_eq!(sum, initial_claim(&c, n, &tables).unwrap());
    compare(&c, &tables, p);
}

#[test]
fn worker_bounds_and_input_free_circuits() {
    let c = Circuit::new(0, vec![Constant(Q::ONE)], 0).unwrap();
    for threads in [0, 17, usize::MAX] {
        assert!(matches!(
            Prover::prepare_parallel(&c, 1, &[], threads),
            Err(Error::ResourceLimit)
        ));
    }
    assert!(matches!(
        Prover::new(&c, 1, &[]).unwrap().with_worker_cutoff(2, 0),
        Err(Error::ResourceLimit)
    ));
    for n in [0, 1, usize::BITS as usize - 1] {
        let (sum, mut p) = Prover::prepare_parallel(&c, n, &[], 16).unwrap();
        assert_eq!(sum, if n == 0 { Q::ONE } else { Q::ZERO });
        for i in 0..n {
            let g = p.round_polynomial().unwrap();
            if i + 1 == n {
                assert_eq!(g.coefficients(), &[Q::ONE]);
            } else {
                assert!(g.coefficients().is_empty());
            }
            p.bind(Q::ONE).unwrap();
        }
        assert!(p.finish().unwrap().is_empty());
    }
}

#[test]
fn direct_preparation_and_fallbacks_preserve_parallel_fold_order() {
    use kyet_sumcheck::Direct;
    let n = 5;
    let bits = Mle::from_evaluations((0..1 << n).map(|i| F2::from(i % 3 == 0)).collect()).unwrap();
    let b = Mle::from_evaluations((0..1 << n).map(|i| base(i + 7)).collect()).unwrap();
    let q = Mle::from_evaluations(
        (0..1 << n)
            .map(|i| Q::new(base(i * i), base(i + 2)))
            .collect(),
    )
    .unwrap();
    let tables = [Table::Bit(&bits), Table::Base(&b), Table::Extension(&q)];
    let gates = vec![
        Input(0),
        Input(1),
        Input(2),
        Mul(1, 2),
        Mul(3, 0),
        Mul(0, 1),
        Add(5, 2),
    ];
    // Native direct scans, then a first-round fallback and a permanent
    // fallback. Every path also exercises three workers and the serial tail.
    for root in [3, 4, 5, 6] {
        let c = Circuit::new(3, gates.clone(), root).unwrap();
        let sum = initial_claim(&c, n, &tables).unwrap();
        for mode in [Direct::Scalar, Direct::Deferred, Direct::Simd] {
            let (computed, prepared) = Prover::prepare_direct(&c, n, &tables, mode).unwrap();
            assert_eq!(computed, sum);
            for prover in [
                prepared,
                Prover::direct(&c, n, &tables, None, mode).unwrap(),
                Prover::direct(&c, n, &tables, Some(sum), mode).unwrap(),
            ] {
                compare(&c, &tables, prover.with_worker_cutoff(3, 1).unwrap());
            }
        }
    }
}
