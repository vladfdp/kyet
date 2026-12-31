//! Held-out whole-proof scaling, including the original ordered opening checks.

use std::{cell::OnceCell, hint::black_box};

use crate::{Fixture, common::flat_group, graph};
use criterion::{BenchmarkId, Criterion, Throughput};
use kyet_field::{Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{
    Direct, EvaluationClaim, MaskDelay, MaskedProver, Prover, RoundPolynomial, Table, Verifier,
    initial_claim,
};
use kyet_sumcheck::{SelectorGroup, SelectorWeights};

const SEED: u64 = 0x6a09_e667_c39d_52f1;
const MIN_PAIRS: usize = 2048;
const GRID_SEED: u64 = 0x9372_068b_4fd1_a5ce;
const CONFIRM_SEED: u64 = 0x4a98_213d_feb5_0ca7;

#[derive(Clone, Copy)]
struct Workers {
    count: usize,
    min_pairs: usize,
}

impl Workers {
    fn scale(count: usize) -> Self {
        Self {
            count,
            min_pairs: MIN_PAIRS,
        }
    }
}

#[derive(Clone, Copy)]
enum Method {
    Reference,
    Default,
    Prepared,
    Generic4,
    Simd(Workers),
    Masks(MaskDelay, Workers),
}

struct Sample<'a> {
    fixture: &'a Fixture,
    tables: Vec<Table<'a>>,
    sum: Q,
    openings: Vec<Q>,
    value: Q,
}

impl<'a> Sample<'a> {
    // Drop each widened table before evaluating the next one. Keep only the
    // reference messages while checking the candidate on the largest cube.
    fn reference(f: &'a Fixture) -> (Self, Vec<RoundPolynomial<Q>>) {
        let n = f.point.len();
        let tables = f.columns();
        let sum = initial_claim(&f.circuit, n, &tables).unwrap();
        let openings: Vec<_> = tables
            .iter()
            .map(|t| {
                let wide = (0..1 << n).map(|i| t.value(i)).collect();
                Mle::from_evaluations(wide)
                    .unwrap()
                    .evaluate(&f.point)
                    .unwrap()
            })
            .collect();
        let value = f.circuit.evaluate(&openings).unwrap();
        let sample = Self {
            fixture: f,
            tables,
            sum,
            openings,
            value,
        };
        let mut trace = Vec::with_capacity(n);
        sample.proof(Method::Reference, |_, g| trace.push(g.clone()));
        assert_eq!(trace.len(), n);
        (sample, trace)
    }

    fn checked(f: &'a Fixture, method: Method) -> Self {
        let (sample, trace) = Self::reference(f);
        sample.proof(method, |i, g| assert_eq!(g, &trace[i]));
        sample
    }

    fn play(
        &self,
        method: Method,
        inputs: &[Table<'_>],
        mut observe: impl FnMut(usize, &RoundPolynomial<Q>),
    ) -> (EvaluationClaim<Q>, Vec<Q>) {
        let f = self.fixture;
        let n = f.point.len();
        // Both prover types use the original verifier and the same challenge order.
        macro_rules! play {
            ($state:expr) => {{
                let (sum, mut prover) = $state;
                assert_eq!(sum, self.sum);
                let mut verifier = Verifier::new(&f.circuit, n, self.sum).unwrap();
                for (i, &r) in f.point.iter().enumerate() {
                    let g = prover.round_polynomial().unwrap();
                    observe(i, &g);
                    verifier.receive_round(g).unwrap();
                    let challenge = black_box(r);
                    verifier.bind(challenge).unwrap();
                    prover.bind(challenge).unwrap();
                }
                (verifier.finish().unwrap(), prover.finish().unwrap())
            }};
        }

        // A grouped SIMD prover needs a reduced cubic. MaskedProver builds its own.
        let reduced =
            (matches!(method, Method::Simd(_)) && f.bits.len() == 8).then(|| graph("mixed"));
        let c = reduced.as_ref().unwrap_or(&f.circuit);
        let state = match method {
            Method::Reference => (
                initial_claim(c, n, inputs).unwrap(),
                Prover::reference(c, n, inputs).unwrap(),
            ),
            Method::Default => (
                initial_claim(c, n, inputs).unwrap(),
                Prover::new(c, n, inputs).unwrap(),
            ),
            Method::Prepared => Prover::prepare(c, n, inputs).unwrap(),
            Method::Generic4 => Prover::prepare_generic_parallel(c, n, inputs, 4).unwrap(),
            Method::Simd(Workers { count: 1, .. }) => {
                Prover::prepare_direct(c, n, inputs, Direct::Simd).unwrap()
            }
            Method::Simd(Workers { count, min_pairs }) => {
                Prover::prepare_direct_parallel(c, n, inputs, Direct::Simd, count, min_pairs)
                    .unwrap()
            }
            Method::Masks(delay, Workers { count, min_pairs }) => {
                let [Table::Bit(bit), Table::Base(base), Table::Extension(ext)] = inputs else {
                    unreachable!("mask methods require a mixed cubic")
                };
                let prepared = if count == 1 {
                    MaskedProver::prepare(bit, base, ext, delay)
                } else {
                    MaskedProver::prepare_parallel(bit, base, ext, delay, count, min_pairs)
                };
                return play!(prepared.unwrap());
            }
        };
        play!(state)
    }

    fn proof(&self, method: Method, observe: impl FnMut(usize, &RoundPolynomial<Q>)) -> Q {
        let f = self.fixture;
        let (terminal, opened) =
            if matches!(method, Method::Simd(_) | Method::Masks(..)) && f.bits.len() == 8 {
                let bits: Vec<_> = f.bits.iter().collect();
                let rows = SelectorGroup::new(&bits).unwrap();
                let inputs = [Table::Bit(rows.sum()), self.tables[8], self.tables[9]];
                let (terminal, three) = self.play(method, &inputs, observe);
                let mut original = rows
                    .openings(&terminal.point, SelectorWeights::Blocks)
                    .unwrap();
                assert_eq!(three[0], original.iter().fold(Q::ZERO, |s, &x| s + x));
                original.extend_from_slice(&three[1..]);
                (terminal, original)
            } else {
                self.play(method, &self.tables, observe)
            };
        assert_eq!(terminal.point, f.point);
        let independent = black_box(self.openings.as_slice());
        assert_eq!(opened, independent);
        terminal.check(&f.circuit, independent).unwrap();
        assert_eq!(terminal.value, self.value);
        terminal.value
    }
}

/// Registers only whole proofs with the same held-out fixture in every method.
pub(crate) fn benchmarks(c: &mut Criterion) {
    let method = match std::env::var("KYET_SUMCHECK")
        .as_deref()
        .unwrap_or("reference")
    {
        "reference" => Method::Reference,
        "default" => Method::Default,
        "prepared" => Method::Prepared,
        "scale_simd" => Method::Simd(Workers::scale(1)),
        "scale_threads4" => Method::Simd(Workers::scale(4)),
        "scale_threads8" => Method::Simd(Workers::scale(8)),
        "scale_generic4" => Method::Generic4,
        "scale_masks3" => Method::Masks(MaskDelay::Three, Workers::scale(1)),
        "scale_masks4" => Method::Masks(MaskDelay::Four, Workers::scale(1)),
        "scale_masks3_threads4" => Method::Masks(MaskDelay::Three, Workers::scale(4)),
        "scale_masks3_threads8" => Method::Masks(MaskDelay::Three, Workers::scale(8)),
        "scale_masks4_threads4" => Method::Masks(MaskDelay::Four, Workers::scale(4)),
        "scale_masks4_threads8" => Method::Masks(MaskDelay::Four, Workers::scale(8)),
        other if other.starts_with("scale_") => panic!("unknown sumcheck configuration {other}"),
        _ => return,
    };
    for name in ["product", "cubic", "mixed", "extension", "mixed10"] {
        let mixed = matches!(name, "mixed" | "mixed10");
        if !mixed && matches!(method, Method::Masks(..)) {
            continue;
        }
        let mut group = flat_group(c, format!("sumcheck/scale_{name}"));
        for n in [8, 12, 16, 18, 20] {
            if n < 16 && !mixed {
                continue;
            }
            let fixture = OnceCell::new();
            let checked = OnceCell::new();
            group.throughput(Throughput::Elements(1 << n));
            group.bench_function(BenchmarkId::new("total", n), |b| {
                let f = fixture.get_or_init(|| Fixture::seeded(name, n, SEED));
                let sample = checked.get_or_init(|| Sample::checked(f, method));
                b.iter(|| black_box(sample).proof(method, |_, _| {}));
            });
        }
        group.finish();
    }
}

/// Sweeps full proofs in either order with one reference trace per selected shape.
pub fn worker_grid(c: &mut Criterion, reverse: bool) {
    grid(c, reverse, "worker_grid", 18, GRID_SEED);
}

/// Repeats selected worker configurations on a fresh 20-variable fixture.
pub fn confirm_grid(c: &mut Criterion, reverse: bool) {
    grid(c, reverse, "confirm_grid", 20, CONFIRM_SEED);
}

fn grid(c: &mut Criterion, reverse: bool, suite: &str, n: usize, seed: u64) {
    let mut shapes = ["product", "cubic", "mixed", "extension", "mixed10"];
    let mut cases = Vec::new();
    for (name, delay) in [
        ("simd", None),
        ("masks3", Some(MaskDelay::Three)),
        ("masks4", Some(MaskDelay::Four)),
    ] {
        let mut add = |count, min_pairs| {
            let workers = Workers { count, min_pairs };
            let method = match delay {
                Some(delay) => Method::Masks(delay, workers),
                None => Method::Simd(workers),
            };
            cases.push((format!("{name}_w{count:02}_m{min_pairs}"), method));
        };
        add(1, MIN_PAIRS);
        for count in 2..=16 {
            for min_pairs in [256, 512, 1024, 2048, 4096, 8192, 16384] {
                add(count, min_pairs);
            }
        }
    }
    if reverse {
        shapes.reverse();
        cases.reverse();
    }

    for shape in shapes {
        let fixture = OnceCell::new();
        let reference = OnceCell::new();
        let mut group = flat_group(c, format!("sumcheck/{suite}/{shape}"));
        group.throughput(Throughput::Elements(1 << n));
        for (id, method) in &cases {
            let method = *method;
            if matches!(method, Method::Masks(..)) && !matches!(shape, "mixed" | "mixed10") {
                continue;
            }
            let checked = OnceCell::new();
            group.bench_function(BenchmarkId::new(id, n), |b| {
                let f = fixture.get_or_init(|| Fixture::seeded(shape, n, seed));
                let (sample, trace) = reference.get_or_init(|| Sample::reference(f));
                checked.get_or_init(|| sample.proof(method, |i, g| assert_eq!(g, &trace[i])));
                b.iter(|| black_box(sample).proof(method, |_, _| {}));
            });
        }
        group.finish();
    }
}
