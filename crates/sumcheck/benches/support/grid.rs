//! Combined effects on single-root products, with adjacent serial controls.
use crate::{Engine, Fixture, Instance, common, initial_claim};
use criterion::{BenchmarkId, Criterion, Throughput};
use kyet_sumcheck::Direct;
use std::{cell::OnceCell, hint::black_box};

/// Register all product, claim, delivery and worker combinations in either order.
pub fn benchmarks(c: &mut Criterion, reverse: bool) {
    let mut shapes = ["product", "cubic", "extension", "mixed"];
    let mut configs = Vec::new();
    for (name, base) in [
        ("none", Engine::Default),
        ("hint", Engine::WithClaim),
        ("prepare", Engine::Prepared),
    ] {
        configs.push((format!("{name}_base_full_1"), base, false, 1));
        for (kind, method) in [
            ("scalar", Direct::Scalar),
            ("defer", Direct::Deferred),
            ("simd", Direct::Simd),
        ] {
            let engine = Engine::Direct(method, name == "hint", name == "prepare");
            for (wire, compact) in [("full", false), ("compact", true)] {
                for workers in [1, 2, 4, 8] {
                    configs.push((
                        format!("{name}_{kind}_{wire}_{workers}"),
                        engine,
                        compact,
                        workers,
                    ));
                }
            }
        }
    }
    if reverse {
        shapes.reverse();
        configs.reverse();
    }
    let n = 16;
    for shape in shapes {
        let fixture = OnceCell::new();
        let mut group = common::flat_group(c, format!("sumcheck/grid/{shape}"));
        group.throughput(Throughput::Elements(1 << n));
        for (name, engine, compact, workers) in &configs {
            let checked = OnceCell::new();
            group.bench_function(BenchmarkId::new(name, n), |b| {
                let f = fixture.get_or_init(|| Fixture::new(shape, n));
                let x = checked
                    .get_or_init(|| Instance::checked_workers(f, *engine, *compact, *workers));
                if engine.prepares() {
                    b.iter(|| x.proof(black_box(x.sum)));
                } else {
                    b.iter(|| x.proof(initial_claim(x.circuit, n, black_box(&x.tables)).unwrap()));
                }
            });
        }
        group.finish();
    }
}
