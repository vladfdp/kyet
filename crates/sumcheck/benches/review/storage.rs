//! Structured prover and opening workloads with a full-convolution preflight.

use std::{cell::OnceCell, hint::black_box};

use super::{Inputs, SEED, binary64, enabled, measure, quadratic128};
use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{
    Batch, Circuit, CompressedRound, FormMode, FormProver, Gate::*, MaskDelay, MaskedProver,
    PackedBits, PackedSelectors, Prover, RoundPolynomial, Source, StreamingProver, Table, Verifier,
    initial_claim,
};

struct Expected<'a> {
    point: &'a [Q],
    sum: Q,
    openings: Vec<Q>,
    rounds: Vec<RoundPolynomial<Q>>,
}

// Evaluate widened originals one at a time, independently of the prover.
fn openings(tables: &[Table<'_>], point: &[Q]) -> Vec<Q> {
    tables
        .iter()
        .map(|t| {
            let entries = (0..1 << point.len()).map(|i| t.value(i)).collect();
            Mle::from_evaluations(entries)
                .unwrap()
                .evaluate(point)
                .unwrap()
        })
        .collect()
}

impl<'a> Expected<'a> {
    fn new(circuit: &Circuit<Q>, tables: &[Table<'_>], point: &'a [Q]) -> Self {
        let n = point.len();
        let sum = initial_claim(circuit, n, tables).unwrap();
        let openings = openings(tables, point);
        let mut p = Prover::reference(circuit, n, tables).unwrap();
        let mut rounds = Vec::with_capacity(n);
        for &r in point {
            rounds.push(p.round_polynomial().unwrap());
            p.bind(r).unwrap();
        }
        assert_eq!(p.finish().unwrap(), openings);
        Self {
            point,
            sum,
            openings,
            rounds,
        }
    }
}

// Use the public verifier and check every full message, even in compressed mode.
// Witness generation, independent openings and reference traces are untimed.
macro_rules! play {
    ($expected:expr, $circuit:expr, $state:expr, $compressed:expr) => {{
        let expected = $expected;
        let circuit = $circuit;
        let (sum, mut prover) = $state;
        assert_eq!(sum, expected.sum);
        let mut verifier = Verifier::new(circuit, expected.point.len(), expected.sum).unwrap();
        for (i, &r) in expected.point.iter().enumerate() {
            let g = prover.round_polynomial().unwrap();
            assert_eq!(g, expected.rounds[i]);
            if $compressed {
                let packet = CompressedRound::encode(&g, circuit.degree_bound()).unwrap();
                verifier.receive_compressed(packet).unwrap();
            } else {
                verifier.receive_round(g).unwrap();
            }
            let challenge = black_box(r);
            verifier.bind(challenge).unwrap();
            prover.bind(challenge).unwrap();
        }
        let terminal = verifier.finish().unwrap();
        assert_eq!(terminal.point, expected.point);
        assert_eq!(prover.finish().unwrap(), expected.openings);
        terminal
            .check(circuit, black_box(&expected.openings))
            .unwrap();
        terminal.value
    }};
}

const FORMATS: [(&str, bool); 2] = [("full", false), ("compact", true)];

fn forms(columns: &[Mle<B>], point: &[Q]) {
    let n = point.len();
    let circuit = Circuit::new(
        6,
        vec![
            Input(0),
            Input(1),
            Input(2),
            Input(3),
            Input(4),
            Input(5),
            Add(0, 1),
            Add(2, 3),
            Add(4, 5),
            Mul(6, 7),
            Mul(8, 9),
        ],
        10,
    )
    .unwrap();
    let groups: [&[usize]; 3] = [&[0, 1], &[2, 3], &[4, 5]];
    let expected = OnceCell::new();
    for (name, mode) in [
        ("materialize", FormMode::Materialize),
        ("recompute", FormMode::Recompute),
    ] {
        for (format, compressed) in FORMATS {
            let id = format!("storage/forms/{name}/{format}/{n}");
            if !enabled(&id) {
                continue;
            }
            let e = expected.get_or_init(|| {
                let tables: Vec<_> = columns.iter().map(Table::Base).collect();
                Expected::new(&circuit, &tables, point)
            });
            measure(&id, || {
                let state = FormProver::prepare(&circuit, columns, groups, mode).unwrap();
                play!(e, &circuit, state, compressed)
            });
        }
    }
}

fn dots(columns: &[Mle<B>], weights: &[Q], point: &[Q]) {
    let n = point.len();
    let graph = Circuit::new(
        4,
        vec![
            Input(0),
            Input(1),
            Input(2),
            Input(3),
            Mul(0, 1),
            Mul(1, 0),
            Mul(2, 2),
            Mul(2, 3),
            Mul(0, 2),
            Mul(0, 3),
        ],
        4,
    )
    .unwrap();
    let tables: Vec<_> = columns[..4].iter().map(Table::Base).collect();
    let sums = OnceCell::new();
    for (name, ids) in [
        ("distinct", &[4, 7, 8, 9][..]),
        ("duplicates", &[4, 5]),
        ("cancel", &[4, 5]),
        ("square", &[6]),
        ("mixed", &[4, 5, 6, 7]),
    ] {
        let expected = OnceCell::new();
        for (format, compressed) in FORMATS {
            let id = format!("storage/dots/{name}/{format}/{n}");
            if !enabled(&id) {
                continue;
            }
            let sums = sums.get_or_init(|| {
                [[0, 1], [1, 0], [2, 2], [2, 3], [0, 2], [0, 3]].map(|[a, b]| {
                    (0..1 << n).fold(Q::ZERO, |s, i| s + tables[a].value(i) * tables[b].value(i))
                })
            });
            let count = if name == "distinct" {
                ids.len()
            } else {
                weights.len()
            };
            let claims: Vec<_> = ids
                .iter()
                .cycle()
                .take(count)
                .map(|&id| (id, sums[id - 4]))
                .collect();
            let weights: Vec<_> = (0..count)
                .map(|i| weights[if name == "cancel" { i / 2 } else { i }])
                .collect();
            let fixed = Batch::new(&graph, n, &claims).unwrap();
            let e = expected.get_or_init(|| {
                let statement = fixed.combine(&weights).unwrap();
                Expected::new(statement.circuit(), &tables, point)
            });
            measure(&id, || {
                let products = fixed.combine_products(black_box(&weights)).unwrap();
                let statement = products.statement();
                let state = (statement.claim(), products.prover(&tables).unwrap());
                play!(e, statement.circuit(), state, compressed)
            });
        }
    }
}

fn mixed(bit: &Mle<F2>, base: &Mle<B>, ext: &Mle<Q>, point: &[Q]) {
    let n = point.len();
    let circuit = Circuit::from_products(3, &[(Q::ONE, &[0, 1, 2])]).unwrap();
    let tables = [Table::Bit(bit), Table::Base(base), Table::Extension(ext)];
    let expected = OnceCell::new();
    let reference = || expected.get_or_init(|| Expected::new(&circuit, &tables, point));
    let packed = PackedBits::pack(bit);
    for (layout, source) in [
        ("dense", Source::Dense(tables[0])),
        ("packed", Source::Packed(&packed)),
    ] {
        let sources = [source, Source::Dense(tables[1]), Source::Dense(tables[2])];
        for (delay, t) in [("immediate", 0), ("penultimate", n - 1), ("all", n)] {
            for (format, compressed) in FORMATS {
                let id = format!("storage/stream/{layout}/{delay}/{format}/{n}");
                if !enabled(&id) {
                    continue;
                }
                let e = reference();
                measure(&id, || {
                    let p = StreamingProver::new(&circuit, n, &sources, t).unwrap();
                    play!(e, &circuit, (p.initial_claim(), p), compressed)
                });
            }
        }
    }
    for (depth, delay) in [(3, MaskDelay::Three), (4, MaskDelay::Four)] {
        for workers in [1, 4] {
            for (format, compressed) in FORMATS {
                let id = format!("storage/masked/d{depth}/w{workers}/{format}/{n}");
                if !enabled(&id) {
                    continue;
                }
                let e = reference();
                measure(&id, || {
                    let state = if workers == 1 {
                        MaskedProver::prepare(bit, base, ext, delay)
                    } else {
                        MaskedProver::prepare_parallel(bit, base, ext, delay, workers, 2048)
                    }
                    .unwrap();
                    play!(e, &circuit, state, compressed)
                });
            }
        }
    }
}

fn packed(bits: &[Mle<F2>], point: &[Q]) {
    for k in [1, 8] {
        let id = format!("storage/packed/open{k}/{}", point.len());
        if !enabled(&id) {
            continue;
        }
        let tables: Vec<_> = bits[..k].iter().map(Table::Bit).collect();
        let expected = openings(&tables, point);
        let packed: Vec<_> = bits[..k].iter().map(PackedBits::pack).collect();
        let refs: Vec<_> = packed.iter().collect();
        let group = PackedSelectors::new(&refs).unwrap();
        measure(&id, || {
            let got = group.openings(black_box(point)).unwrap();
            assert_eq!(got, expected);
            got
        });
    }
}

/// Runs fixed-seed storage cases with the same input sequence for any filter.
pub(super) fn run() {
    for n in [8, 16, 18] {
        let mut rng = Inputs::new(SEED);
        let bits: Vec<_> = (0..8)
            .map(|_| {
                Mle::from_evaluations(rng.table(1 << n, |r| F2::from(r.word() & 1 != 0))).unwrap()
            })
            .collect();
        let base: Vec<_> = (0..6)
            .map(|_| Mle::from_evaluations(rng.table(1 << n, binary64)).unwrap())
            .collect();
        let ext = Mle::from_evaluations(rng.table(1 << n, quadratic128)).unwrap();
        let point = rng.table(n, quadratic128);
        let weights = rng.table(64, quadratic128);
        forms(&base, &point);
        dots(&base, &weights, &point);
        mixed(&bits[0], &base[0], &ext, &point);
        packed(&bits, &point);
    }
}
