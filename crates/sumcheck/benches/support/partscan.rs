//! Whole-proof comparisons of explicit SIMD scans with and without workers.

use std::{cell::OnceCell, hint::black_box};

use crate::{Engine, Fixture, Instance, common::flat_group};
use criterion::{BenchmarkId, Criterion, Throughput};
use kyet_field::Quadratic128 as Q;
use kyet_sumcheck::{Direct, Prover, Verifier};

fn proof<const CHECK: bool>(x: &Instance<'_>, count: usize, cutoff: usize, supplied: bool) -> Q {
    let n = x.point.len();
    let mode = Direct::Simd;
    let (sum, mut p) = if supplied {
        let sum = black_box(x.sum);
        let p = Prover::direct(x.circuit, n, &x.tables, Some(sum), mode).unwrap();
        let p = if count == 1 {
            p
        } else {
            p.with_direct_workers(count, cutoff).unwrap()
        };
        (sum, p)
    } else {
        let (sum, p) = if count == 1 {
            Prover::prepare_direct(x.circuit, n, &x.tables, mode)
        } else {
            Prover::prepare_direct_parallel(x.circuit, n, &x.tables, mode, count, cutoff)
        }
        .unwrap();
        assert_eq!(sum, x.sum);
        (sum, p)
    };
    let mut baseline = CHECK.then(|| Prover::reference(x.circuit, n, &x.tables).unwrap());
    let mut verifier = Verifier::new(x.circuit, n, sum).unwrap();
    for &challenge in x.point {
        let g = p.round_polynomial().unwrap();
        if let Some(other) = &mut baseline {
            assert_eq!(g, other.round_polynomial().unwrap());
        }
        verifier.receive_round(g).unwrap();
        let r = black_box(challenge);
        verifier.bind(r).unwrap();
        p.bind(r).unwrap();
        if let Some(other) = &mut baseline {
            other.bind(r).unwrap();
        }
    }
    let values = black_box(p.finish().unwrap());
    if let Some(other) = baseline {
        assert_eq!(values, other.finish().unwrap());
        assert_eq!(values, x.openings);
    }
    let terminal = verifier.finish().unwrap();
    terminal.check(x.circuit, black_box(&x.openings)).unwrap();
    terminal.value
}

/// Registers prepared and supplied typed SIMD scans for the selected worker limit.
pub fn benchmarks(c: &mut Criterion) {
    let (count, cutoff) = match std::env::var("KYET_SUMCHECK").as_deref() {
        Ok("partscan1") => (1, 2048),
        Ok("partscan2") => (2, 2048),
        Ok("partscan4") => (4, 2048),
        Ok("partscan8") => (8, 2048),
        Ok("partscan4_fine") => (4, 256),
        Ok("partscan4_coarse") => (4, 8192),
        other => panic!("unknown sumcheck configuration {other:?}"),
    };
    for name in ["product", "cubic", "mixed", "extension"] {
        let mut group = flat_group(c, format!("sumcheck/partscan_{name}"));
        for n in [12, 16, 18] {
            let inputs = OnceCell::new();
            let checked = OnceCell::new();
            group.throughput(Throughput::Elements(1 << n));
            for (stage, supplied) in [("prepare", false), ("supplied", true)] {
                group.bench_function(BenchmarkId::new(stage, n), |b| {
                    let f = inputs.get_or_init(|| Fixture::new(name, n));
                    let x = checked.get_or_init(|| {
                        let x = Instance::checked(f, Engine::Reference, false);
                        proof::<true>(&x, count, cutoff, false);
                        proof::<true>(&x, count, cutoff, true);
                        x
                    });
                    b.iter(|| proof::<false>(black_box(x), count, cutoff, supplied));
                });
            }
        }
        group.finish();
    }
}
