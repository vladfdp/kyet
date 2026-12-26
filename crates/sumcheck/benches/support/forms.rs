//! Same seeded originals, challenges and circuits as the six-input cubic cases.

use std::{cell::OnceCell, hint::black_box};

use crate::{Engine, Fixture, Instance, common::flat_group};
use criterion::{BenchmarkId, Criterion, Throughput};
use kyet_field::{Binary64 as B, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{FormMode, FormProver, Prover, Verifier, initial_claim};

const GROUPS: [&[usize]; 3] = [&[0, 1], &[2, 3], &[4, 5]];

fn run<const CHECK: bool>(
    x: &Instance<'_>,
    columns: &[Mle<B>],
    mode: FormMode,
    sum: Option<Q>,
) -> Q {
    let n = x.point.len();
    let (sum, mut p) = match sum {
        Some(s) => (
            s,
            FormProver::new(x.circuit, columns, GROUPS, mode, Some(s)).unwrap(),
        ),
        None => FormProver::prepare(x.circuit, columns, GROUPS, mode).unwrap(),
    };
    if CHECK {
        assert_eq!(sum, x.sum);
    }
    let mut v = Verifier::new(x.circuit, n, sum).unwrap();
    let mut baseline = CHECK.then(|| Prover::reference(x.circuit, n, &x.tables).unwrap());
    for &challenge in x.point {
        let g = p.round_polynomial().unwrap();
        if let Some(other) = &mut baseline {
            assert_eq!(g, other.round_polynomial().unwrap());
        }
        v.receive_round(g).unwrap();
        let r = black_box(challenge);
        v.bind(r).unwrap();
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
    let terminal = v.finish().unwrap();
    terminal.check(x.circuit, black_box(&x.openings)).unwrap();
    terminal.value
}

/// Registers the two linear-form schedules and their ordinary dense baselines.
pub fn benchmarks(c: &mut Criterion) {
    let (engine, mode) = match std::env::var("KYET_SUMCHECK")
        .as_deref()
        .unwrap_or("reference")
    {
        "reference" => (Engine::Reference, None),
        "default" => (Engine::Default, None),
        "prepared" => (Engine::Prepared, None),
        "forms_materialize_prepare" => (Engine::Prepared, Some(FormMode::Materialize)),
        "forms_recompute_prepare" => (Engine::Prepared, Some(FormMode::Recompute)),
        "forms_materialize" => (Engine::Reference, Some(FormMode::Materialize)),
        "forms_recompute" => (Engine::Reference, Some(FormMode::Recompute)),
        _ => return,
    };
    let prepared = engine.prepares();
    for name in ["factored", "shared", "expanded"] {
        let mut group = flat_group(c, format!("sumcheck/forms_{name}"));
        for n in [8, 12, 16, 18] {
            let fixture = OnceCell::new();
            let checked = OnceCell::new();
            group.throughput(Throughput::Elements(1 << n));
            for stage in ["total", "supplied"] {
                if prepared && stage == "supplied" {
                    continue;
                }
                group.bench_function(BenchmarkId::new(stage, n), |b| {
                    let f = fixture.get_or_init(|| Fixture::new(name, n));
                    let x = checked.get_or_init(|| {
                        let x = Instance::checked(f, engine, false);
                        if let Some(method) = mode {
                            run::<true>(&x, &f.base, method, (!prepared).then_some(x.sum));
                        }
                        x
                    });
                    b.iter(|| {
                        let sum = if stage == "total" && !prepared {
                            initial_claim(x.circuit, n, black_box(&x.tables)).unwrap()
                        } else {
                            black_box(x.sum)
                        };
                        match mode {
                            Some(method) => run::<false>(
                                x,
                                black_box(&f.base),
                                method,
                                (!prepared).then_some(sum),
                            ),
                            None => x.proof(sum),
                        }
                    })
                });
            }
        }
        group.finish();
    }
}
