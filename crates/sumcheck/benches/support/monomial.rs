//! Whole-proof comparisons for products of 4, 5, 8, 12 and 16 Binary64 inputs.

use std::{cell::OnceCell, hint::black_box};

use crate::{
    Engine, Fixture, Instance,
    common::{Inputs, SEED, binary64, flat_group, quadratic128},
};
use criterion::{BenchmarkId, Criterion, Throughput};
use kyet_field::{Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{Circuit, Monomial, Options, ProductKernel, Prover, Verifier, initial_claim};

fn fixture(d: usize, n: usize) -> Fixture {
    // Match the standard degree8 case, including column and challenge order.
    let mut rng = Inputs::new(SEED);
    let ids = (0..d).collect::<Vec<_>>();
    Fixture {
        circuit: Circuit::from_products(d, &[(Q::ONE, &ids)]).unwrap(),
        bits: Vec::new(),
        base: (0..d)
            .map(|_| Mle::from_evaluations(rng.table(1 << n, binary64)).unwrap())
            .collect(),
        extension: Vec::new(),
        point: rng.table(n, quadratic128),
        permute: false,
    }
}

fn proof<const CHECK: bool>(x: &Instance<'_>, mode: Monomial, supplied: bool) -> Q {
    let n = x.point.len();
    let (sum, mut prover) = if supplied {
        let sum = black_box(x.sum);
        (
            sum,
            Prover::monomial(x.circuit, n, &x.tables, Some(sum), mode).unwrap(),
        )
    } else {
        Prover::prepare_monomial(x.circuit, n, &x.tables, mode).unwrap()
    };
    if CHECK || !supplied {
        assert_eq!(sum, x.sum);
    }
    let mut verifier = Verifier::new(x.circuit, n, sum).unwrap();
    let mut baseline = CHECK.then(|| Prover::reference(x.circuit, n, &x.tables).unwrap());
    for &challenge in x.point {
        let g = prover.round_polynomial().unwrap();
        if let Some(other) = &mut baseline {
            assert_eq!(g, other.round_polynomial().unwrap());
        }
        verifier.receive_round(g).unwrap();
        let r = black_box(challenge);
        verifier.bind(r).unwrap();
        prover.bind(r).unwrap();
        if let Some(other) = &mut baseline {
            other.bind(r).unwrap();
        }
    }
    let values = black_box(prover.finish().unwrap());
    if let Some(other) = baseline {
        assert_eq!(values, other.finish().unwrap());
        assert_eq!(values, x.openings);
    }
    let terminal = verifier.finish().unwrap();
    terminal.check(x.circuit, black_box(&x.openings)).unwrap();
    terminal.value
}

/// Registers monomial scans, dense controls and bounded interpolation.
pub fn benchmarks(c: &mut Criterion) {
    let (engine, method) = match std::env::var("KYET_SUMCHECK")
        .as_deref()
        .unwrap_or("reference")
    {
        "reference" => (Engine::Reference, None),
        "default" => (Engine::Default, None),
        "with_claim" => (Engine::WithClaim, None),
        "prepared" => (Engine::Prepared, None),
        "monomial_iter" => (Engine::Reference, Some(Monomial::Iterative)),
        "monomial_balanced" => (Engine::Reference, Some(Monomial::Balanced)),
        "monomial_interp" => (
            Engine::Explicit(Options {
                product: ProductKernel::Interpolate,
                ..Default::default()
            }),
            None,
        ),
        other if other.starts_with("monomial_") => panic!("unknown sumcheck configuration {other}"),
        _ => return,
    };
    for d in [4, 5, 8, 12, 16] {
        let mut group = flat_group(c, format!("sumcheck/monomial{d}"));
        for n in [8, 12, 16] {
            let inputs = OnceCell::new();
            let checked = OnceCell::new();
            group.throughput(Throughput::Elements(1 << n));
            for stage in ["total", "supplied"] {
                let supplied = stage == "supplied";
                if supplied && engine.prepares() {
                    continue;
                }
                group.bench_function(BenchmarkId::new(stage, n), |b| {
                    let f = inputs.get_or_init(|| fixture(d, n));
                    let x = checked.get_or_init(|| {
                        let x = Instance::checked(f, engine, false);
                        if let Some(mode) = method {
                            proof::<true>(&x, mode, false);
                            proof::<true>(&x, mode, true);
                        }
                        x
                    });
                    if let Some(mode) = method {
                        b.iter(|| proof::<false>(black_box(x), mode, supplied));
                    } else if supplied || engine.prepares() {
                        b.iter(|| x.proof(black_box(x.sum)));
                    } else {
                        b.iter(|| {
                            let sum = initial_claim(x.circuit, n, black_box(&x.tables)).unwrap();
                            x.proof(sum)
                        });
                    }
                });
            }
        }
        group.finish();
    }
}
