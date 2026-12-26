//! Whole-proof controls for blockwise openings and delayed parity with a restart.

#[path = "fastsel_core.rs"]
mod fastsel_core;

use super::{FAST, Mode, proof, proof_packed};
use crate::{Engine, Fixture, Instance, common::flat_group};
use criterion::{BenchmarkId, Criterion, Throughput};
use fastsel_core::masked;
use kyet_field::{Field, Quadratic128 as Q};
use kyet_sumcheck::{Direct, PackedBits, Prover, Verifier, initial_claim};
use kyet_sumcheck::{SelectorGroup, SelectorWeights};
use std::{cell::OnceCell, hint::black_box};

#[derive(Clone, Copy)]
enum Path {
    Reference,
    Prepared,
    Split(Direct),
    Packed,
    Blocks(Direct),
    Masks3,
    Masks4,
}

fn prefix<const CHECK: bool, const STOP: usize>(
    f: &Fixture,
    x: &Instance<'_>,
    rows: &SelectorGroup,
) -> Q {
    let n = x.point.len();
    let mut oracle = CHECK.then(|| Prover::reference(x.circuit, n, &x.tables).unwrap());
    let mut verifier = Verifier::new(x.circuit, n, x.sum).unwrap();
    let mut point = x.point.iter();
    let last = masked::<STOP>(rows.sum(), &f.base[0], &f.extension[0], x.sum, |g| {
        if let Some(other) = &mut oracle {
            assert_eq!(g, other.round_polynomial().unwrap());
        }
        verifier.receive_round(g).unwrap();
        let r = black_box(*point.next().unwrap());
        verifier.bind(r).unwrap();
        if let Some(other) = &mut oracle {
            other.bind(r).unwrap();
        }
        r
    });
    let terminal = verifier.finish().unwrap();
    let mut openings = rows
        .openings(&terminal.point, SelectorWeights::Blocks)
        .unwrap();
    if CHECK {
        assert_eq!(last[0], openings.iter().fold(Q::ZERO, |s, &x| s + x));
    }
    openings.extend_from_slice(&last[1..]);
    if let Some(other) = oracle {
        assert_eq!(openings, x.openings);
        assert_eq!(openings, other.finish().unwrap());
    }
    black_box(openings);
    terminal.check(x.circuit, black_box(&x.openings)).unwrap();
    terminal.value
}

fn run<const CHECK: bool>(f: &Fixture, x: &Instance<'_>, path: Path) -> Q {
    match path {
        Path::Reference => {
            x.proof(initial_claim(x.circuit, x.point.len(), black_box(&x.tables)).unwrap())
        }
        Path::Prepared => x.proof(black_box(x.sum)),
        Path::Split(mode) => proof::<CHECK>(
            f,
            x,
            Mode {
                direct: Some(mode),
                ..FAST
            },
        ),
        Path::Blocks(mode) => proof::<CHECK>(
            f,
            x,
            Mode {
                direct: Some(mode),
                weights: SelectorWeights::Blocks,
                ..FAST
            },
        ),
        Path::Packed => {
            let packed: Vec<_> = f.bits.iter().map(PackedBits::pack).collect();
            proof_packed::<CHECK>(&packed, x)
        }
        Path::Masks3 | Path::Masks4 => {
            let bits: Vec<_> = f.bits.iter().collect();
            let rows = SelectorGroup::new(&bits).unwrap();
            if matches!(path, Path::Masks3) {
                prefix::<CHECK, 3>(f, x, &rows)
            } else {
                prefix::<CHECK, 4>(f, x, &rows)
            }
        }
    }
}

/// Register a dense-input total for each full proof. No supplied or packed input stage.
pub(super) fn benchmarks(c: &mut Criterion) {
    let path = match std::env::var("KYET_SUMCHECK")
        .as_deref()
        .unwrap_or("reference")
    {
        "reference" => Path::Reference,
        "prepared" => Path::Prepared,
        "sel_split" => Path::Split(Direct::Deferred),
        "sel_simd" => Path::Split(Direct::Simd),
        "sel_packed" => Path::Packed,
        "sel_blocks" => Path::Blocks(Direct::Deferred),
        "sel_blocks_simd" => Path::Blocks(Direct::Simd),
        "sel_masks3" => Path::Masks3,
        "sel_masks4" => Path::Masks4,
        _ => return,
    };
    let engine = if matches!(path, Path::Reference) {
        Engine::Reference
    } else {
        Engine::Prepared
    };
    let mut group = flat_group(c, "sumcheck/fast_selectors");
    for n in [8, 12, 16, 18] {
        let fixture = OnceCell::new();
        let checked = OnceCell::new();
        group.throughput(Throughput::Elements(1 << n));
        group.bench_function(BenchmarkId::new("total", n), |b| {
            let f = fixture.get_or_init(|| Fixture::new("mixed10", n));
            let x = checked.get_or_init(|| {
                let x = Instance::checked(f, engine, false);
                run::<true>(f, &x, path);
                x
            });
            b.iter(|| run::<false>(black_box(f), x, path));
        });
    }
    group.finish();
}
