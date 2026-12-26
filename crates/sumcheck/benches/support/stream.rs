//! Same seeded columns, openings, expression and dense engines as mixed10.

use std::{cell::OnceCell, hint::black_box};

use crate::{Engine, Fixture, Instance, common};
use criterion::{BenchmarkId, Criterion, Throughput};
use kyet_field::Quadratic128 as Q;
use kyet_sumcheck::{PackedBits, Prover, Source, StreamingProver, Table, Verifier, initial_claim};

pub(super) fn pack(fixture: &Fixture) -> Vec<PackedBits> {
    fixture.bits.iter().map(PackedBits::pack).collect()
}

pub(super) fn sources<'a>(fixture: &'a Fixture, packed: &'a [PackedBits]) -> Vec<Source<'a>> {
    packed
        .iter()
        .map(Source::Packed)
        .chain(fixture.base.iter().map(|t| Source::Dense(Table::Base(t))))
        .chain(
            fixture
                .extension
                .iter()
                .map(|t| Source::Dense(Table::Extension(t))),
        )
        .collect()
}

// The untimed check compares every coefficient and input evaluation with the
// dense reference. Timed runs only require the independent verifier openings.
pub(super) fn run<const CHECK: bool>(
    x: &Instance<'_>,
    inputs: &[Source<'_>],
    delay: usize,
    supplied: Option<Q>,
) -> Q {
    let n = x.point.len();
    let mut p = StreamingProver::new(x.circuit, n, inputs, delay).unwrap();
    let sum = supplied.unwrap_or_else(|| p.initial_claim());
    let mut v = Verifier::new(x.circuit, n, sum).unwrap();
    let mut reference = CHECK.then(|| {
        assert_eq!(sum, x.sum);
        Prover::reference(x.circuit, n, &x.tables).unwrap()
    });
    for &challenge in x.point {
        let message = p.round_polynomial().unwrap();
        if let Some(other) = &mut reference {
            assert_eq!(message, other.round_polynomial().unwrap());
        }
        v.receive_round(message).unwrap();
        let r = black_box(challenge);
        v.bind(r).unwrap();
        p.bind(r).unwrap();
        if let Some(other) = &mut reference {
            other.bind(r).unwrap();
        }
    }
    let values = black_box(p.finish().unwrap());
    if let Some(other) = reference {
        assert_eq!(values, x.openings);
        assert_eq!(values, other.finish().unwrap());
    }
    let terminal = v.finish().unwrap();
    terminal.check(x.circuit, black_box(&x.openings)).unwrap();
    terminal.value
}

/// Measures packing, delayed materialization and complete streaming on mixed10.
pub fn benchmarks(c: &mut Criterion) {
    let mode = std::env::var("KYET_SUMCHECK").unwrap_or_else(|_| "reference".into());
    let mut group = common::flat_group(c, "sumcheck/stream10");
    for n in [8, 12, 16, 18] {
        let (engine, delay) = match mode.as_str() {
            "reference" => (Engine::Reference, None),
            "default" => (Engine::Default, None),
            "packed" => (Engine::Reference, Some(0)),
            "delay2" => (Engine::Reference, Some(2)),
            "delay4" => (Engine::Reference, Some(4)),
            "stream" => (Engine::Reference, Some(n)),
            other => panic!("unknown stream configuration {other}"),
        };
        let fixture = OnceCell::new();
        let checked = OnceCell::new();
        group.throughput(Throughput::Elements(1 << n));
        for stage in ["total", "supplied"] {
            group.bench_function(BenchmarkId::new(stage, n), |b| {
                let f = fixture.get_or_init(|| Fixture::new("mixed10", n));
                let x = checked.get_or_init(|| {
                    let x = Instance::checked(f, engine, false);
                    if let Some(t) = delay {
                        run::<true>(&x, &sources(f, &pack(f)), t, None);
                    }
                    x
                });
                match (delay, stage) {
                    (None, "total") => b.iter(|| {
                        let sum = initial_claim(x.circuit, n, black_box(&x.tables)).unwrap();
                        x.proof(sum)
                    }),
                    (None, _) => b.iter(|| x.proof(black_box(x.sum))),
                    (Some(t), "total") => b.iter(|| {
                        let packed = pack(black_box(f));
                        let inputs = sources(f, &packed);
                        run::<false>(x, &inputs, t, None)
                    }),
                    (Some(t), _) => {
                        let packed = pack(f);
                        let inputs = sources(f, &packed);
                        b.iter(|| run::<false>(x, black_box(&inputs), t, Some(black_box(x.sum))))
                    }
                }
            });
        }
    }
    group.finish();
}
