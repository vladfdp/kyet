//! Exhaustive screening of the explicit CPU option space on complete proofs.

use std::{cell::OnceCell, hint::black_box};

use crate::{Engine, Fixture, Instance, WORKLOADS, common};
use criterion::{BenchmarkId, Criterion, Throughput};
use kyet_sumcheck::{Options, ProductKernel::*, initial_claim};

/// Encode the six product choices and seven independent switches in a stable ID.
fn variant(code: usize) -> (Engine, bool) {
    let product = [
        Schoolbook,
        QuadraticThree,
        QuadraticClaim,
        CubicClaim,
        CubicAlpha,
        Interpolate,
    ][code >> 7];
    let enabled = |bit: usize| code & bit != 0;
    let options = Options {
        schedule: enabled(1),
        prune: enabled(2),
        squares: enabled(4),
        native: enabled(8),
        fuse: enabled(16),
        product,
    };
    let engine = if enabled(32) {
        Engine::Explicit(options)
    } else {
        Engine::Unhinted(options)
    };
    (engine, enabled(64))
}

/// Reversing both loops lets each variant occur early and late. Filter by
/// workload or mask for costlier follow-ups on larger cubes.
pub fn benchmarks(c: &mut Criterion, reverse: bool) {
    let mut workloads = WORKLOADS.to_vec();
    let mut codes: Vec<usize> = (0..768).collect();
    if reverse {
        workloads.reverse();
        codes.reverse();
    }
    for name in workloads {
        let mut group = common::flat_group(c, format!("sumcheck/search/{name}"));
        for n in [8, 12, 16, 18] {
            if n == 18 && name != "mixed10" {
                continue;
            }
            let fixture = OnceCell::new();
            group.throughput(Throughput::Elements(1 << n));
            for &code in &codes {
                let checked = OnceCell::new();
                group.bench_function(BenchmarkId::new(format!("mask{code:03}"), n), |b| {
                    let f = fixture.get_or_init(|| Fixture::new(name, n));
                    let (engine, compressed) = variant(code);
                    let x = checked.get_or_init(|| Instance::checked(f, engine, compressed));
                    b.iter(|| {
                        let sum = initial_claim(x.circuit, n, black_box(&x.tables)).unwrap();
                        x.proof(sum)
                    })
                });
            }
        }
        group.finish();
    }
}
