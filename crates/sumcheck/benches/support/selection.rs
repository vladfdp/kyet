//! Held-out checks of constructor selection against the previous CPU policy.
use crate::{Engine, Fixture, Instance, common, initial_claim};
use criterion::{BenchmarkId, Criterion, Throughput};
use std::{cell::OnceCell, hint::black_box};

/// Share one held-out input and challenge vector across all claim boundaries.
pub fn benchmarks(c: &mut Criterion, selected: bool) {
    for name in [
        "product",
        "square",
        "unused",
        "cubic",
        "extension",
        "mixed",
        "permuted",
        "constant",
        "shared_square",
        "degree8",
        "mixed10",
    ] {
        let mut group = common::flat_group(c, format!("sumcheck/check_{name}"));
        for n in [7, 8, 12, 16, 18] {
            if n == 18 && !matches!(name, "product" | "cubic" | "mixed" | "mixed10") {
                continue;
            }
            let fixture = OnceCell::new();
            group.throughput(Throughput::Elements(1 << n));
            for (stage, engine) in [
                ("total", Engine::Default),
                ("supplied", Engine::WithClaim),
                ("prepare", Engine::Prepared),
            ] {
                let mode = if selected {
                    engine
                } else {
                    match engine {
                        Engine::WithClaim => Engine::OldHint,
                        _ => Engine::Workers {
                            count: 1,
                            cutoff: 2048,
                            prepare: engine.prepares(),
                        },
                    }
                };
                let checked = OnceCell::new();
                group.bench_function(BenchmarkId::new(stage, n), |b| {
                    let f = fixture.get_or_init(|| Fixture::seeded(name, n, 0x71b4_983a_26d5_1ce7));
                    let x = checked.get_or_init(|| Instance::checked(f, mode, false));
                    if stage == "total" {
                        b.iter(|| {
                            x.proof(initial_claim(x.circuit, n, black_box(&x.tables)).unwrap())
                        });
                    } else {
                        b.iter(|| x.proof(black_box(x.sum)));
                    }
                });
            }
        }
        group.finish();
    }
}
