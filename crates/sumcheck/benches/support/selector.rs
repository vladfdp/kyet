//! End-to-end selector aggregation. The original verifier still checks ten inputs.
use std::{cell::OnceCell, hint::black_box};

use crate::{Engine, Fixture, Instance, common, graph};
use criterion::{BenchmarkId, Criterion, Throughput};
use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{
    CompressedRound, Direct, Prover, SelectorGroup, SelectorWeights, Table, Verifier, initial_claim,
};
use kyet_sumcheck::{PackedBits, PackedSelectors};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Mode {
    weights: SelectorWeights,
    direct: Option<Direct>,
    compressed: bool,
}

const FAST: Mode = Mode {
    weights: SelectorWeights::Split,
    direct: Some(Direct::Deferred),
    compressed: false,
};

fn proof<const CHECK: bool>(f: &Fixture, x: &Instance<'_>, mode: Mode) -> Q {
    let bits = f.bits.iter().collect::<Vec<_>>();
    let group = SelectorGroup::new(&bits).unwrap();
    prove::<CHECK>(x, mode, group.sum(), |point| {
        group.openings(point, mode.weights).unwrap()
    })
}

fn proof_packed<const CHECK: bool>(bits: &[PackedBits], x: &Instance<'_>) -> Q {
    let refs = bits.iter().collect::<Vec<_>>();
    let group = PackedSelectors::new(&refs).unwrap();
    prove::<CHECK>(x, FAST, group.sum(), |point| group.openings(point).unwrap())
}

fn prove<const CHECK: bool>(
    x: &Instance<'_>,
    mode: Mode,
    selector: &Mle<F2>,
    openings: impl FnOnce(&[Q]) -> Vec<Q>,
) -> Q {
    let n = x.point.len();
    let c = graph("mixed");
    let inputs = [Table::Bit(selector), x.tables[8], x.tables[9]];
    let (sum, mut p) = match mode.direct {
        Some(method) => Prover::prepare_direct(&c, n, &inputs, method),
        None => Prover::prepare(&c, n, &inputs),
    }
    .unwrap();
    assert_eq!(sum, x.sum);
    let mut v = Verifier::new(x.circuit, n, x.sum).unwrap();
    let mut oracle = CHECK.then(|| Prover::reference(x.circuit, n, &x.tables).unwrap());
    for &challenge in x.point {
        let g = p.round_polynomial().unwrap();
        if let Some(other) = &mut oracle {
            assert_eq!(g, other.round_polynomial().unwrap());
        }
        if mode.compressed {
            v.receive_compressed(CompressedRound::encode(&g, x.circuit.degree_bound()).unwrap())
                .unwrap();
        } else {
            v.receive_round(g).unwrap();
        }
        let r = black_box(challenge);
        v.bind(r).unwrap();
        p.bind(r).unwrap();
        if let Some(other) = &mut oracle {
            other.bind(r).unwrap();
        }
    }
    let last = p.finish().unwrap();
    let terminal = v.finish().unwrap();
    let mut opened = openings(&terminal.point);
    if CHECK {
        assert_eq!(last[0], opened.iter().fold(Q::ZERO, |a, &x| a + x));
    }
    opened.extend_from_slice(&last[1..]);
    if let Some(other) = oracle {
        assert_eq!(opened, x.openings);
        assert_eq!(opened, other.finish().unwrap());
    }
    black_box(opened);
    terminal.check(x.circuit, black_box(&x.openings)).unwrap();
    terminal.value
}

pub(super) fn fast(f: &Fixture, x: &Instance<'_>) -> Q {
    proof::<false>(f, x, FAST)
}

pub(super) fn validate(f: &Fixture, x: &Instance<'_>) {
    proof::<true>(f, x, FAST);
}

#[path = "fastsel.rs"]
mod fastsel;

/// Compare the original terminal weight schedules with ordinary ten-column proofs.
pub fn benchmarks(c: &mut Criterion) {
    fastsel::benchmarks(c);
    packed_benchmarks(c);
    let (engine, mode) = match std::env::var("KYET_SUMCHECK")
        .as_deref()
        .unwrap_or("reference")
    {
        "reference" => (Engine::Reference, None),
        "default" => (Engine::Default, None),
        "prepared" => (Engine::Prepared, None),
        "sel" => (
            Engine::Prepared,
            Some(Mode {
                direct: None,
                ..FAST
            }),
        ),
        "sel_dense" => (
            Engine::Prepared,
            Some(Mode {
                weights: SelectorWeights::Dense,
                ..FAST
            }),
        ),
        "sel_stream" => (
            Engine::Prepared,
            Some(Mode {
                weights: SelectorWeights::Stream,
                ..FAST
            }),
        ),
        "sel_scalar" => (
            Engine::Prepared,
            Some(Mode {
                direct: Some(Direct::Scalar),
                ..FAST
            }),
        ),
        "sel_simd" => (
            Engine::Prepared,
            Some(Mode {
                direct: Some(Direct::Simd),
                ..FAST
            }),
        ),
        "sel_compact" => (
            Engine::Prepared,
            Some(Mode {
                compressed: true,
                ..FAST
            }),
        ),
        "sel_split" => (Engine::Prepared, Some(FAST)),
        _ => return,
    };
    let mut group = common::flat_group(c, "sumcheck/selectors");
    for n in [8, 12, 16, 18] {
        let fixture = OnceCell::new();
        let checked = OnceCell::new();
        group.throughput(Throughput::Elements(1 << n));
        group.bench_function(BenchmarkId::new("total", n), |b| {
            let f = fixture.get_or_init(|| Fixture::new("mixed10", n));
            let x = checked.get_or_init(|| {
                let x = Instance::checked(f, engine, false);
                match mode {
                    Some(FAST) => validate(f, &x),
                    Some(m) => {
                        proof::<true>(f, &x, m);
                    }
                    None => {}
                }
                x
            });
            match mode {
                Some(FAST) => b.iter(|| fast(black_box(f), x)),
                Some(m) => b.iter(|| proof::<false>(black_box(f), x, m)),
                None if engine.prepares() => b.iter(|| x.proof(black_box(x.sum))),
                None => {
                    b.iter(|| x.proof(initial_claim(x.circuit, n, black_box(&x.tables)).unwrap()))
                }
            }
        });
    }
    group.finish();
}

fn packed_benchmarks(c: &mut Criterion) {
    let mode = std::env::var("KYET_SUMCHECK").unwrap_or_else(|_| "reference".into());
    let engine = match mode.as_str() {
        "reference" => Engine::Reference,
        "prepared" | "sel_split" | "sel_packed" => Engine::Prepared,
        _ => return,
    };
    let mut group = common::flat_group(c, "sumcheck/packed_selectors");
    for n in [8, 12, 16, 18] {
        let fixture = OnceCell::new();
        let checked = OnceCell::new();
        group.throughput(Throughput::Elements(1 << n));
        for stage in ["total", "ready"] {
            group.bench_function(BenchmarkId::new(stage, n), |b| {
                let f = fixture.get_or_init(|| Fixture::new("mixed10", n));
                let pack = || f.bits.iter().map(PackedBits::pack).collect::<Vec<_>>();
                let x = checked.get_or_init(|| {
                    let x = Instance::checked(f, engine, false);
                    validate(f, &x);
                    proof_packed::<true>(&pack(), &x);
                    x
                });
                match mode.as_str() {
                    "sel_packed" if stage == "total" => {
                        b.iter(|| proof_packed::<false>(&pack(), x))
                    }
                    "sel_packed" => {
                        let packed = pack();
                        b.iter(|| proof_packed::<false>(black_box(&packed), x));
                    }
                    "sel_split" => b.iter(|| fast(black_box(f), x)),
                    "prepared" => b.iter(|| x.proof(black_box(x.sum))),
                    _ => b.iter(|| {
                        x.proof(initial_claim(x.circuit, n, black_box(&x.tables)).unwrap())
                    }),
                }
            });
        }
    }
    group.finish();
}
