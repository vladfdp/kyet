//! Seeded interactive sumcheck workloads.
#[path = "support/batch.rs"]
mod batch;
#[path = "support/claimbench.rs"]
mod claimbench;
#[allow(dead_code)]
#[path = "../../../benches/common/mod.rs"]
mod common;
#[path = "support/eq.rs"]
mod eq;
#[path = "support/forms.rs"]
mod forms;
#[cfg(feature = "parallel")]
#[path = "support/grid.rs"]
mod grid;
#[path = "support/interleaved.rs"]
mod interleaved;
#[path = "support/monomial.rs"]
mod monomial;
#[cfg(feature = "parallel")]
#[path = "support/partscan.rs"]
mod partscan;
#[cfg(feature = "parallel")]
#[path = "support/scale.rs"]
mod scale;
#[path = "support/search.rs"]
mod search;
#[cfg(feature = "parallel")]
#[path = "support/selection.rs"]
mod selection;
#[path = "support/selector.rs"]
mod selector;
#[path = "support/stream.rs"]
mod stream;

use std::{cell::OnceCell, hint::black_box};

use common::{Inputs, SEED, binary64, quadratic128};
use criterion::{BatchSize, BenchmarkId, Criterion, Throughput, criterion_group};
use kyet_field::{Binary64 as B, ExtensionField, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{
    Circuit, EvaluationClaim, Gate::*, Options, ProductKernel, Prover, Table, Verifier,
    initial_claim,
};

const WORKLOADS: &[&str] = &[
    "linear",
    "holdout",
    "extension",
    "degree0",
    "product",
    "square",
    "shared_square",
    "cubic",
    "factored",
    "shared",
    "expanded",
    "unused",
    "degree8",
    "flat",
    "mixed",
    "mixed10",
    "permuted",
    "constant",
];

fn graph(name: &str) -> Circuit<Q> {
    let build = |k, tail: Vec<_>| {
        let mut gates: Vec<_> = (0..k).map(Input).collect();
        gates.extend(tail);
        let output = gates.len() - 1;
        Circuit::new(k, gates, output).unwrap()
    };
    match name {
        "degree0" => build(1, vec![Constant(Q::new(B::ZERO, B::ONE))]),
        "holdout" => build(4, vec![Add(0, 1), Add(2, 3), Mul(4, 4), Mul(6, 5)]),
        "extension" => build(3, vec![Mul(0, 1), Mul(3, 2)]),
        "linear" => build(2, vec![Add(0, 1)]),
        "product" => build(2, vec![Mul(0, 1)]),
        "square" => build(1, vec![Mul(0, 0)]),
        "shared_square" => build(3, vec![Mul(0, 0), Mul(3, 1), Mul(3, 2), Add(4, 5)]),
        "cubic" | "mixed" => build(3, vec![Mul(0, 1), Mul(3, 2)]),
        "permuted" => build(3, vec![Mul(1, 2), Mul(3, 0)]),
        "constant" => build(
            3,
            vec![
                Mul(0, 1),
                Mul(3, 2),
                Constant(Q::new(B::ZERO, B::ONE)),
                Add(4, 5),
            ],
        ),
        "factored" => build(
            6,
            vec![Add(0, 1), Add(2, 3), Add(4, 5), Mul(6, 7), Mul(9, 8)],
        ),
        "shared" => build(
            6,
            vec![
                Add(0, 1),
                Add(2, 3),
                Mul(6, 7),
                Mul(8, 4),
                Mul(8, 5),
                Add(9, 10),
            ],
        ),
        "expanded" => {
            let terms: Vec<_> = (0..8)
                .map(|i| [i & 1, 2 + ((i >> 1) & 1), 4 + (i >> 2)])
                .collect();
            let weighted: Vec<_> = terms.iter().map(|t| (Q::ONE, t.as_slice())).collect();
            Circuit::from_products(6, &weighted).unwrap()
        }
        "unused" => Circuit::new(
            2,
            vec![
                Input(0),
                Input(1),
                Mul(0, 1),
                Mul(2, 2),
                Mul(3, 3),
                Mul(4, 4),
            ],
            2,
        )
        .unwrap(),
        "degree8" => Circuit::from_products(8, &[(Q::ONE, &[0, 1, 2, 3, 4, 5, 6, 7])]).unwrap(),
        "flat" => Circuit::from_products(
            6,
            &[(Q::ONE, &[0, 1]), (Q::ONE, &[2, 3]), (Q::ONE, &[4, 5])],
        )
        .unwrap(),
        "mixed10" => {
            let mut gates = vec![Add(0, 1)];
            gates.extend((2..8).map(|i| Add(i + 8, i)));
            gates.extend([Mul(16, 8), Mul(17, 9)]);
            build(10, gates)
        }
        _ => unreachable!(),
    }
}

struct Fixture {
    circuit: Circuit<Q>,
    bits: Vec<Mle<F2>>,
    base: Vec<Mle<B>>,
    extension: Vec<Mle<Q>>,
    point: Vec<Q>,
    permute: bool,
}

impl Fixture {
    fn new(name: &str, n: usize) -> Self {
        let held_out = matches!(name, "holdout" | "extension");
        Self::seeded(name, n, if held_out { !SEED } else { SEED })
    }

    fn seeded(name: &str, n: usize, seed: u64) -> Self {
        let circuit = graph(name);
        let bit_count = match name {
            "mixed10" => 8,
            "mixed" | "permuted" | "constant" => 1,
            _ => 0,
        };
        let mut rng = Inputs::new(seed);
        let bits = (0..bit_count)
            .map(|_| {
                Mle::from_evaluations(rng.table(1 << n, |r| F2::from(r.word() & 1 == 1))).unwrap()
            })
            .collect();
        let base = (0..if name == "extension" {
            0
        } else if bit_count > 0 {
            1
        } else {
            circuit.input_count()
        })
            .map(|_| Mle::from_evaluations(rng.table(1 << n, binary64)).unwrap())
            .collect();
        let extension = (0..if name == "extension" {
            3
        } else {
            usize::from(bit_count > 0)
        })
            .map(|_| Mle::from_evaluations(rng.table(1 << n, quadratic128)).unwrap())
            .collect();
        let point = rng.table(n, quadratic128);
        Self {
            circuit,
            bits,
            base,
            extension,
            point,
            permute: name == "permuted",
        }
    }

    fn columns(&self) -> Vec<Table<'_>> {
        let mut tables: Vec<_> = self
            .bits
            .iter()
            .map(Table::Bit)
            .chain(self.base.iter().map(Table::Base))
            .chain(self.extension.iter().map(Table::Extension))
            .collect();
        if self.permute {
            tables.rotate_right(1);
        }
        tables
    }
}

struct Instance<'a> {
    circuit: &'a Circuit<Q>,
    tables: Vec<Table<'a>>,
    point: &'a [Q],
    sum: Q,
    openings: Vec<Q>,
    engine: Engine,
    compressed: bool,
    #[cfg(feature = "parallel")]
    grid_workers: usize,
}

#[derive(Clone, Copy)]
enum Engine {
    Reference,
    Default,
    WithClaim,
    #[cfg(feature = "parallel")]
    Generic {
        hint: bool,
    },
    #[cfg(feature = "parallel")]
    GenericPrepared,
    Prepared,
    Direct(kyet_sumcheck::Direct, bool, bool),
    #[cfg(feature = "parallel")]
    Workers {
        count: usize,
        cutoff: usize,
        prepare: bool,
    },
    Explicit(Options),
    Unhinted(Options),
}

impl Engine {
    fn prepares(self) -> bool {
        match self {
            Self::Prepared => true,
            #[cfg(feature = "parallel")]
            Self::GenericPrepared => true,
            Self::Direct(_, _, prepare) => prepare,
            #[cfg(feature = "parallel")]
            Self::Workers { prepare, .. } => prepare,
            _ => false,
        }
    }
}

type State<'a> = (Prover<'a>, Verifier<Q>);

impl<'a> Instance<'a> {
    fn checked(f: &'a Fixture, engine: Engine, compressed: bool) -> Self {
        Self::checked_workers(f, engine, compressed, 1)
    }

    fn checked_workers(
        f: &'a Fixture,
        engine: Engine,
        compressed: bool,
        grid_workers: usize,
    ) -> Self {
        #[cfg(not(feature = "parallel"))]
        let _ = grid_workers;
        let tables = f.columns();
        let point = &f.point;
        let sum = initial_claim(&f.circuit, point.len(), &tables).unwrap();
        // Evaluate each original column independently, outside the measured operation.
        let openings = tables
            .iter()
            .map(|t| {
                let wide = (0..1 << point.len()).map(|i| t.value(i)).collect();
                Mle::from_evaluations(wide)
                    .unwrap()
                    .evaluate(point)
                    .unwrap()
            })
            .collect();
        let instance = Self {
            circuit: &f.circuit,
            tables,
            point,
            sum,
            openings,
            engine,
            compressed,
            #[cfg(feature = "parallel")]
            grid_workers,
        };
        let (mut p, mut v) = instance.start(sum);
        let mut reference =
            Prover::reference(instance.circuit, point.len(), &instance.tables).unwrap();
        for &r in point {
            let g = p.round_polynomial().unwrap();
            assert_eq!(g, reference.round_polynomial().unwrap());
            instance.receive(&mut v, g);
            v.bind(r).unwrap();
            p.bind(r).unwrap();
            reference.bind(r).unwrap();
        }
        assert_eq!(reference.finish().unwrap(), instance.openings);
        assert_eq!(p.finish().unwrap(), instance.openings);
        v.finish()
            .unwrap()
            .check(instance.circuit, &instance.openings)
            .unwrap();
        instance
    }

    fn start(&self, sum: Q) -> State<'_> {
        let n = self.point.len();
        let state = (
            match self.engine {
                #[cfg(feature = "parallel")]
                Engine::Workers {
                    count,
                    cutoff,
                    prepare,
                } => {
                    if prepare {
                        let (computed, p) =
                            Prover::prepare_parallel(self.circuit, n, &self.tables, count).unwrap();
                        assert_eq!(computed, sum);
                        Ok(p)
                    } else {
                        Prover::new(self.circuit, n, &self.tables)
                            .unwrap()
                            .with_worker_cutoff(count, cutoff)
                    }
                }
                Engine::Direct(mode, _, true) => {
                    let (computed, p) =
                        Prover::prepare_direct(self.circuit, n, &self.tables, mode).unwrap();
                    assert_eq!(computed, sum);
                    Ok(p)
                }
                Engine::Direct(mode, hint, false) => {
                    Prover::direct(self.circuit, n, &self.tables, hint.then_some(sum), mode)
                }
                Engine::Prepared => {
                    let (computed, p) = Prover::prepare(self.circuit, n, &self.tables).unwrap();
                    assert_eq!(computed, sum);
                    Ok(p)
                }
                Engine::Reference => Prover::reference(self.circuit, n, &self.tables),
                Engine::Default => Prover::new(self.circuit, n, &self.tables),
                #[cfg(feature = "parallel")]
                Engine::Generic { hint } => {
                    Prover::generic(self.circuit, n, &self.tables, hint.then_some(sum), 1)
                }
                #[cfg(feature = "parallel")]
                Engine::GenericPrepared => {
                    let (computed, p) =
                        Prover::prepare_generic_parallel(self.circuit, n, &self.tables, 1).unwrap();
                    assert_eq!(computed, sum);
                    Ok(p)
                }
                Engine::WithClaim => Prover::with_claim(self.circuit, n, &self.tables, sum),
                Engine::Unhinted(options) => {
                    Prover::with_options(self.circuit, n, &self.tables, options, None)
                }
                Engine::Explicit(options) => {
                    Prover::with_options(self.circuit, n, &self.tables, options, Some(sum))
                }
            }
            .unwrap(),
            Verifier::new(self.circuit, n, sum).unwrap(),
        );
        #[cfg(feature = "parallel")]
        if self.grid_workers > 1 {
            return (state.0.with_workers(self.grid_workers).unwrap(), state.1);
        }
        state
    }

    fn receive(&self, v: &mut Verifier<Q>, g: kyet_sumcheck::RoundPolynomial<Q>) {
        if self.compressed {
            let msg =
                kyet_sumcheck::CompressedRound::encode(&g, self.circuit.degree_bound()).unwrap();
            v.receive_compressed(msg).unwrap();
        } else {
            v.receive_round(g).unwrap();
        }
    }

    fn message(&self, (p, v): &mut State<'_>) {
        self.receive(v, p.round_polynomial().unwrap());
    }

    fn bind((p, v): &mut State<'_>, r: Q) {
        v.bind(r).unwrap();
        p.bind(r).unwrap();
    }

    fn run<'s>(&self, mut state: State<'s>, from: usize) -> State<'s> {
        for &r in &self.point[from..] {
            self.message(&mut state);
            Self::bind(&mut state, black_box(r));
        }
        state
    }

    fn proof(&self, sum: Q) -> Q {
        let (p, v) = self.run(self.start(sum), 0);
        black_box(p.finish().unwrap());
        let final_claim = v.finish().unwrap();
        final_claim
            .check(self.circuit, black_box(&self.openings))
            .unwrap();
        final_claim.value
    }
}

/// Time the first bind and the next delivery around an untimed cache probe.
///
/// Read one byte per 128 bytes from a separate 32 MiB buffer to put pressure
/// on the folded tables between calls. This does not guarantee cache eviction.
fn bind_and_deliver(x: &Instance<'_>, iterations: u64, pressure: &[u8]) -> std::time::Duration {
    use std::time::{Duration, Instant};
    let mut total = Duration::ZERO;
    for _ in 0..iterations {
        let mut state = x.start(x.sum);
        x.message(&mut state);
        let start = Instant::now();
        Instance::bind(black_box(&mut state), black_box(x.point[0]));
        total += start.elapsed();

        let mut value = 0u64;
        for &byte in black_box(pressure).iter().step_by(128) {
            value += u64::from(byte);
        }
        black_box(value);

        let start = Instant::now();
        x.message(black_box(&mut state));
        total += start.elapsed();
        black_box(state);
    }
    total
}

fn benchmarks(c: &mut Criterion) {
    let mut options = Options::default();
    let mut compressed = false;
    let widths = width_diagnostics_enabled();
    let mode = match std::env::var("KYET_SUMCHECK") {
        Ok(mode) => mode,
        Err(std::env::VarError::NotPresent) => "reference".into(),
        Err(_) => panic!("invalid KYET_SUMCHECK encoding"),
    };
    #[cfg(feature = "parallel")]
    {
        if matches!(mode.as_str(), "worker_grid" | "worker_grid_rev") {
            scale::worker_grid(c, mode == "worker_grid_rev");
            return;
        }
        if matches!(mode.as_str(), "confirm_grid" | "confirm_grid_rev") {
            scale::confirm_grid(c, mode == "confirm_grid_rev");
            return;
        }
        scale::benchmarks(c);
        if mode.starts_with("scale_") {
            return;
        }
    }
    claimbench::benchmarks(c);
    batch::claim_benchmarks(c);
    if mode == "direct_sum" || mode == "serial" || mode.ends_with("_direct_sum") {
        return;
    }
    if matches!(
        mode.as_str(),
        "reference" | "default" | "with_claim" | "eq_split" | "eq_stream"
    ) {
        eq::benchmarks(c);
    }
    if matches!(mode.as_str(), "eq_split" | "eq_stream") {
        return;
    }
    if matches!(
        mode.as_str(),
        "reference" | "default" | "packed" | "delay2" | "delay4" | "stream"
    ) {
        stream::benchmarks(c);
    }
    if matches!(mode.as_str(), "packed" | "delay2" | "delay4" | "stream") {
        return;
    }
    if matches!(
        mode.as_str(),
        "reference" | "batch" | "factored_batch" | "dots"
    ) {
        batch::benchmarks(c);
    }
    if matches!(mode.as_str(), "batch" | "factored_batch" | "dots") {
        return;
    }
    #[cfg(feature = "parallel")]
    let workers = match mode.as_str() {
        "workers2" => Some((2, 2048, false)),
        "workers4" => Some((4, 2048, false)),
        "workers8" => Some((8, 2048, false)),
        "fine4" => Some((4, 256, false)),
        "coarse4" => Some((4, 8192, false)),
        "prepared2" => Some((2, 2048, true)),
        "prepared4" => Some((4, 2048, true)),
        "prepared8" => Some((8, 2048, true)),
        _ => None,
    };
    use kyet_sumcheck::Direct;
    let direct = match mode.split('_').next() {
        Some("scalar") => Some(Direct::Scalar),
        Some("deferred") => Some(Direct::Deferred),
        Some("simd") => Some(Direct::Simd),
        _ => None,
    };
    if matches!(mode.as_str(), "sweep" | "sweep_rev") {
        search::benchmarks(c, mode == "sweep_rev");
        return;
    }
    if matches!(
        mode.as_str(),
        "reference"
            | "default"
            | "prepared"
            | "sel"
            | "sel_scalar"
            | "sel_stream"
            | "sel_split"
            | "sel_simd"
            | "sel_dense"
            | "sel_compact"
            | "sel_packed"
            | "sel_blocks"
            | "sel_blocks_simd"
            | "sel_masks3"
            | "sel_masks4"
    ) {
        selector::benchmarks(c);
    }
    if matches!(
        mode.as_str(),
        "sel"
            | "sel_scalar"
            | "sel_stream"
            | "sel_split"
            | "sel_simd"
            | "sel_dense"
            | "sel_compact"
            | "sel_packed"
            | "sel_blocks"
            | "sel_blocks_simd"
            | "sel_masks3"
            | "sel_masks4"
    ) {
        return;
    }
    if matches!(
        mode.as_str(),
        "reference" | "default" | "forms_materialize" | "forms_recompute"
    ) {
        forms::benchmarks(c);
    }
    if matches!(mode.as_str(), "forms_materialize" | "forms_recompute") {
        return;
    }
    if matches!(
        mode.as_str(),
        "prepared" | "eq_split_prepare" | "eq_stream_prepare"
    ) {
        eq::benchmarks(c);
        if mode != "prepared" {
            return;
        }
    }
    if matches!(
        mode.as_str(),
        "prepared" | "forms_materialize_prepare" | "forms_recompute_prepare"
    ) {
        forms::benchmarks(c);
        if mode != "prepared" {
            return;
        }
    }
    monomial::benchmarks(c);
    if mode.starts_with("monomial_") {
        return;
    }
    #[cfg(feature = "parallel")]
    if matches!(mode.as_str(), "grid" | "grid_rev") {
        grid::benchmarks(c, mode == "grid_rev");
        return;
    }
    #[cfg(feature = "parallel")]
    if matches!(mode.as_str(), "previous" | "selected") {
        selection::benchmarks(c, mode == "selected");
        return;
    }
    #[cfg(feature = "parallel")]
    if mode.starts_with("partscan") {
        partscan::benchmarks(c);
        return;
    }
    let mut product_set = false;
    for choice in mode.split('+') {
        if direct.is_some() {
            break;
        }
        if matches!(choice, "q3" | "q2" | "c7" | "alpha" | "interpolate") {
            assert!(!product_set, "specify a single product kernel");
            product_set = true;
        }
        #[cfg(feature = "parallel")]
        if workers.is_some() {
            break;
        }
        match choice {
            "reference" | "default" | "prepared" | "with_claim" if mode == choice => {}
            "compressed" => compressed = true,
            "q3" => options.product = ProductKernel::QuadraticThree,
            "q2" => options.product = ProductKernel::QuadraticClaim,
            "c7" => options.product = ProductKernel::CubicClaim,
            "alpha" => options.product = ProductKernel::CubicAlpha,
            "interpolate" => options.product = ProductKernel::Interpolate,
            "squares" => options.squares = true,
            "native" => options.native = true,
            "fused" => options.fuse = true,
            "schedule" => options.schedule = true,
            "prune" => options.prune = true,
            other => panic!("unknown sumcheck configuration {other}"),
        }
    }
    let engine = match mode.as_str() {
        "reference" => Engine::Reference,
        "default" => Engine::Default,
        "prepared" => Engine::Prepared,
        "with_claim" => Engine::WithClaim,
        #[cfg(feature = "parallel")]
        _ if workers.is_some() => {
            let (count, cutoff, prepare) = workers.unwrap();
            Engine::Workers {
                count,
                cutoff,
                prepare,
            }
        }
        _ if direct.is_some() => {
            let suffix = mode.split_once('_').map_or("", |(_, suffix)| suffix);
            assert!(
                matches!(suffix, "hint" | "prepare") || !mode.contains('_'),
                "invalid direct variant"
            );
            Engine::Direct(direct.unwrap(), suffix == "hint", suffix == "prepare")
        }
        _ => Engine::Explicit(options),
    };
    for &name in WORKLOADS {
        let mut group = common::flat_group(c, format!("sumcheck/{name}"));
        for n in [8, 12, 16, 18] {
            if n == 18 && name != "mixed10" {
                continue;
            }
            let fixture = OnceCell::new();
            let checked = OnceCell::new();
            // Defer witness generation and validation until Criterion selects this case.
            let get = || {
                checked.get_or_init(|| {
                    Instance::checked(
                        fixture.get_or_init(|| Fixture::new(name, n)),
                        engine,
                        compressed,
                    )
                })
            };
            if widths {
                print_widths(name, get());
            }
            group.throughput(Throughput::Elements(1 << n));
            if name == "mixed10" && !engine.prepares() {
                // Keep the same allocation live for both conditions. A lazy
                // buffer also avoids the sweep allocation for unrelated cases.
                let storage = OnceCell::new();
                const PROBE_BYTES: usize = 32 << 20;
                for (id, bytes) in [("adjacent", 0), ("pressure", PROBE_BYTES)] {
                    group.bench_function(BenchmarkId::new(id, n), |b| {
                        let x = get();
                        let buffer = storage.get_or_init(|| vec![1u8; PROBE_BYTES]);
                        b.iter_custom(|iterations| {
                            bind_and_deliver(x, iterations, &buffer[..bytes])
                        });
                    });
                }
            }
            for stage in [
                "claim", "first", "bind", "later", "supplied", "total", "convert", "delivery",
                "terminal",
            ] {
                if engine.prepares() && stage != "total" {
                    continue;
                }
                if matches!(stage, "delivery" | "terminal") {
                    group.throughput(Throughput::Elements(1));
                }
                group.bench_function(BenchmarkId::new(stage, n), |b| {
                    let x = get();
                    let claim = || initial_claim(x.circuit, n, black_box(&x.tables)).unwrap();
                    let pending = || {
                        let mut state = x.start(x.sum);
                        x.message(&mut state);
                        state
                    };
                    match stage {
                        "claim" => b.iter(claim),
                        "first" => b.iter(|| {
                            let mut state = x.start(x.sum);
                            x.message(&mut state);
                            black_box(state)
                        }),
                        "bind" => b.iter_batched_ref(
                            pending,
                            |state| Instance::bind(black_box(state), x.point[0]),
                            BatchSize::PerIteration,
                        ),
                        "later" => b.iter_batched(
                            || {
                                let mut state = pending();
                                Instance::bind(&mut state, x.point[0]);
                                state
                            },
                            |state| x.run(black_box(state), 1),
                            BatchSize::PerIteration,
                        ),
                        "supplied" => b.iter(|| x.proof(black_box(x.sum))),
                        "total" if engine.prepares() => b.iter(|| x.proof(black_box(x.sum))),
                        "total" => b.iter(|| x.proof(claim())),
                        "convert" => b.iter(|| {
                            for table in black_box(&x.tables) {
                                for i in 0..1 << n {
                                    black_box(table.value(i));
                                }
                            }
                        }),
                        "delivery" => {
                            let g = x.start(x.sum).0.round_polynomial().unwrap();
                            b.iter_batched(
                                || (g.clone(), Verifier::new(x.circuit, n, x.sum).unwrap()),
                                |(g, mut v)| {
                                    x.receive(&mut v, black_box(g));
                                    v
                                },
                                BatchSize::PerIteration,
                            );
                        }
                        "terminal" => {
                            let terminal = EvaluationClaim {
                                point: x.point.to_vec(),
                                value: x.circuit.evaluate(&x.openings).unwrap(),
                            };
                            b.iter(|| {
                                black_box(&terminal)
                                    .check(x.circuit, black_box(&x.openings))
                                    .unwrap()
                            });
                        }
                        _ => unreachable!(),
                    }
                });
            }
        }
        group.finish();
    }

    let mut group = common::flat_group(c, "sumcheck/scaling");
    let values = Inputs::new(SEED).table(512, quadratic128);
    let alpha = B::from_bits(2).unwrap();
    assert!(
        values
            .iter()
            .all(|&x| x.mul_base(alpha) == x * Q::embed(alpha))
    );
    group.throughput(Throughput::Elements(512));
    for mixed in [true, false] {
        group.bench_function(if mixed { "base" } else { "wide" }, |b| {
            b.iter(|| {
                for &x in black_box(&values) {
                    black_box(if mixed {
                        x.mul_base(alpha)
                    } else {
                        x * Q::embed(alpha)
                    });
                }
            })
        });
    }
}

criterion_group! {
    name = sumcheck;
    config = common::criterion();
    targets = benchmarks
}
fn main() {
    if std::env::var("KYET_SUMCHECK").as_deref() == Ok("interleaved") {
        interleaved::run();
    } else {
        sumcheck();
        Criterion::default().configure_from_args().final_summary();
    }
}

// A separate untimed walk keeps diagnostics out of Criterion's measured loops.
fn print_widths(name: &str, x: &Instance<'_>) {
    let n = x.point.len();
    let d = x.circuit.degree_bound();
    let (mut prover, mut verifier) = x.start(x.sum);
    let mut lengths = Vec::with_capacity(n);
    let mut compressed = 0;
    for &r in x.point {
        let g = prover.round_polynomial().unwrap();
        let msg = kyet_sumcheck::CompressedRound::encode(&g, d).unwrap();
        lengths.push(g.coefficients().len());
        compressed += msg.elements().len();
        assert_eq!(msg.elements().len(), d.max(1));
        verifier.receive_compressed(msg).unwrap();
        verifier.bind(r).unwrap();
        prover.bind(r).unwrap();
    }
    assert_eq!(prover.finish().unwrap(), x.openings);
    verifier
        .finish()
        .unwrap()
        .check(x.circuit, &x.openings)
        .unwrap();
    let normalized = lengths.iter().sum::<usize>();
    let per_round = lengths
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let fixed = (d + 1) * n;
    println!("widths\t{name}\t{n}\t{d}\t{normalized}\t{fixed}\t{compressed}\t{per_round}");
}

// A normal sample collection never enables the diagnostic, even if the
// caller leaves the environment variable set after listing the cases.
fn width_diagnostics_enabled() -> bool {
    let enabled = std::env::var_os("KYET_SUMCHECK_WIDTHS").is_some()
        && std::env::args_os().any(|arg| arg == "--list" || arg == "--test");
    if enabled {
        println!(
            "widths\tworkload\tn\tdegree\tnormalized\tfixed\tcompressed\tnormalized_per_round"
        );
    }
    enabled
}
