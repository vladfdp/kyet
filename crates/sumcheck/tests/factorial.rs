//! Cross the typed product layouts with constant wrappers, claims, worker
//! partitions and both message formats. Release reaches production cutoffs.
#![cfg(feature = "parallel")]

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{
    Circuit, CompressedRound, Direct, Gate::*, Prover, Table, Verifier, direct_claim, initial_claim,
};

fn base(i: usize) -> B {
    B::from_bits((i as u64 + 13).wrapping_mul(0xda94_2042_e4dd_58b5)).unwrap()
}

fn run(n: usize, workers: &[usize], minimums: &[usize]) {
    let point: Vec<_> = (0..n)
        .map(|i| match i {
            1 => Q::ZERO,
            2 => Q::ONE,
            _ => Q::new(base(17 * i), base(31 * i + 11)),
        })
        .collect();
    let bit = Mle::from_evaluations(
        (0..1 << n)
            .map(|i| F2::from((i * i + i + 1) % 7 < 3))
            .collect(),
    )
    .unwrap();
    let bases: [_; 3] = core::array::from_fn(|j| {
        Mle::from_evaluations((0..1 << n).map(|i| base(5 * i + 2 * j)).collect()).unwrap()
    });
    let wide: [_; 3] = core::array::from_fn(|j| {
        Mle::from_evaluations(
            (0..1 << n)
                .map(|i| Q::new(base(11 * i + 5 * j), base(i * i + 13 * j)))
                .collect(),
        )
        .unwrap()
    });
    let f = Table::Bit(&bit);
    let [a, b, c] = bases.each_ref().map(Table::Base);
    let [x, y, z] = wide.each_ref().map(Table::Extension);
    let k = Q::new(base(29), base(47));
    for tables in [
        vec![f],
        vec![a],
        vec![x], // squares
        vec![a, b],
        vec![x, b],
        vec![y, z], // quadratics
        vec![a, b, c],
        vec![x, y, z],
        vec![x, f, b],
        vec![a, b, f],
        vec![b, x, c],
        vec![z, a, y],
        vec![x, y, f], // cubics
    ] {
        let inputs = tables.len();
        let openings: Vec<_> = tables
            .iter()
            .map(|t| {
                let values = (0..1 << n).map(|i| t.value(i)).collect();
                Mle::from_evaluations(values)
                    .unwrap()
                    .evaluate(&point)
                    .unwrap()
            })
            .collect();
        for wrappers in 0..4 {
            let mut gates: Vec<_> = (0..inputs).map(Input).collect();
            gates.push(Mul(0, usize::from(inputs != 1)));
            if inputs == 3 {
                gates.push(Mul(2, 3));
            }
            if wrappers & 1 != 0 {
                let i = gates.len();
                gates.push(Constant(k));
                gates.push(Mul(i, i - 1));
            }
            if wrappers & 2 != 0 {
                let i = gates.len();
                gates.push(Constant(k));
                gates.push(Add(i - 1, i));
            }
            let root = gates.len() - 1;
            let circuit = Circuit::new(inputs, gates, root).unwrap();
            let sum = initial_claim(&circuit, n, &tables).unwrap();
            assert_eq!(direct_claim(&circuit, n, &tables).unwrap(), sum);
            let mut reference = Prover::reference(&circuit, n, &tables).unwrap();
            let mut messages = vec![];
            for &r in &point {
                messages.push(reference.round_polynomial().unwrap());
                reference.bind(r).unwrap();
            }
            assert_eq!(reference.finish().unwrap(), openings);
            for &count in workers {
                for &cutoff in minimums {
                    macro_rules! play {
                        ($p:expr) => {{
                            let mut p = $p;
                            let mut full = Verifier::new(&circuit, n, sum).unwrap();
                            let mut compressed = Verifier::new(&circuit, n, sum).unwrap();
                            for (&r, expected) in point.iter().zip(&messages) {
                                let g = p.round_polynomial().unwrap();
                                assert_eq!(
                                    &g, expected,
                                    "n={n} workers={count} cutoff={cutoff} wrappers={wrappers}"
                                );
                                let packet =
                                    CompressedRound::encode(&g, circuit.degree_bound()).unwrap();
                                full.receive_round(g).unwrap();
                                compressed.receive_compressed(packet).unwrap();
                                full.bind(r).unwrap();
                                compressed.bind(r).unwrap();
                                p.bind(r).unwrap();
                            }
                            assert_eq!(p.finish().unwrap(), openings);
                            let terminal = full.finish().unwrap();
                            assert_eq!(terminal, compressed.finish().unwrap());
                            assert_eq!(terminal.point, point);
                            terminal.check(&circuit, &openings).unwrap();
                        }};
                    }
                    for hint in [None, Some(sum)] {
                        let p = match hint {
                            None => Prover::new(&circuit, n, &tables),
                            Some(s) => Prover::with_claim(&circuit, n, &tables, s),
                        }
                        .unwrap();
                        play!(p.with_worker_cutoff(count, cutoff).unwrap());
                        for mode in [Direct::Scalar, Direct::Deferred, Direct::Simd] {
                            let p = Prover::direct(&circuit, n, &tables, hint, mode).unwrap();
                            play!(p.with_direct_workers(count, cutoff).unwrap());
                        }
                    }
                    for mode in [Direct::Scalar, Direct::Deferred, Direct::Simd] {
                        let (computed, p) =
                            Prover::prepare_pooled(&circuit, n, &tables, mode, count, cutoff)
                                .unwrap();
                        assert_eq!(computed, sum);
                        play!(p);
                    }
                }
            }
        }
    }
}

#[test]
fn parallel_product_matrix() {
    if cfg!(debug_assertions) {
        run(4, &[3], &[1]);
    } else {
        run(13, &[1, 2, 3, 4, 8], &[256, 2048, 8192]);
        run(13, &[16], &[255]);
        run(14, &[4], &[2048]);
        run(15, &[8], &[2048]);
    }
}
