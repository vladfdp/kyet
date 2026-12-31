//! Separate claim acquisition with a matched known-sum prover in both arms.

use std::{cell::OnceCell, hint::black_box};

use crate::{Engine, Fixture, Instance, common::flat_group};
use criterion::{BenchmarkId, Criterion, Throughput};
use kyet_field::Quadratic128 as Q;
use kyet_sumcheck::{direct_claim, initial_claim};

fn scan<const DIRECT: bool>(x: &Instance<'_>) -> Q {
    let n = x.point.len();
    let t = black_box(x.tables.as_slice());
    if DIRECT {
        direct_claim(x.circuit, n, t).unwrap()
    } else {
        initial_claim(x.circuit, n, t).unwrap()
    }
}

fn register<const DIRECT: bool>(c: &mut Criterion) {
    for name in [
        "product",
        "square",
        "cubic",
        "mixed",
        "permuted",
        "extension",
        "constant",
    ] {
        let mut group = flat_group(c, format!("sumcheck/claimscan_{name}"));
        for n in [8, 12, 16, 18] {
            let fixture = OnceCell::new();
            let checked = OnceCell::new();
            group.throughput(Throughput::Elements(1 << n));
            for stage in ["claim", "total"] {
                group.bench_function(BenchmarkId::new(stage, n), |b| {
                    let f = fixture.get_or_init(|| Fixture::new(name, n));
                    let x = checked.get_or_init(|| {
                        let x = Instance::checked(f, Engine::WithClaim, false);
                        // The same known-sum constructor receives the exact same
                        // scalar. Instance::checked verifies every round and opening.
                        assert_eq!(scan::<true>(&x), x.sum);
                        x
                    });
                    if stage == "claim" {
                        b.iter(|| scan::<DIRECT>(x));
                    } else {
                        b.iter(|| x.proof(scan::<DIRECT>(x)));
                    }
                });
            }
        }
        group.finish();
    }
}

/// Register ordinary and typed scans with matched total-proof boundaries.
pub fn benchmarks(c: &mut Criterion) {
    match std::env::var("KYET_SUMCHECK")
        .as_deref()
        .unwrap_or("reference")
    {
        "reference" => register::<false>(c),
        "direct_sum" => register::<true>(c),
        _ => {}
    }
}
