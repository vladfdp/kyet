//! Held-out whole-proof scaling, including the original ordered opening checks.

use std::{cell::OnceCell, hint::black_box};

use crate::{Fixture, common::flat_group, graph};
use criterion::{BenchmarkId, Criterion, Throughput};
use kyet_field::{Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{
    Circuit, Direct, EvaluationClaim, Prover, RoundPolynomial, Table, Verifier, initial_claim,
};
use kyet_sumcheck::{SelectorGroup, SelectorWeights};

const SEED: u64 = 0x6a09_e667_c39d_52f1;
const MIN_PAIRS: usize = 2048;

#[derive(Clone, Copy)]
enum Method {
    Reference,
    Default,
    Prepared,
    Generic4,
    Simd(usize),
}

impl Method {
    fn start<'a>(self, c: &'a Circuit<Q>, n: usize, t: &'a [Table<'a>]) -> (Q, Prover<'a>) {
        match self {
            Self::Reference => (
                initial_claim(c, n, t).unwrap(),
                Prover::reference(c, n, t).unwrap(),
            ),
            Self::Default => (
                initial_claim(c, n, t).unwrap(),
                Prover::new(c, n, t).unwrap(),
            ),
            Self::Prepared => Prover::prepare(c, n, t).unwrap(),
            Self::Generic4 => Prover::prepare_parallel(c, n, t, 4).unwrap(),
            Self::Simd(1) => Prover::prepare_direct(c, n, t, Direct::Simd).unwrap(),
            Self::Simd(count) => {
                Prover::prepare_direct_parallel(c, n, t, Direct::Simd, count, MIN_PAIRS).unwrap()
            }
        }
    }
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
    fn checked(f: &'a Fixture, method: Method) -> Self {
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
        sample.proof(method, |i, g| assert_eq!(g, &trace[i]));
        sample
    }

    fn play(
        &self,
        method: Method,
        reduced: &Circuit<Q>,
        inputs: &[Table<'_>],
        mut observe: impl FnMut(usize, &RoundPolynomial<Q>),
    ) -> (EvaluationClaim<Q>, Vec<Q>) {
        let f = self.fixture;
        let (sum, mut prover) = method.start(reduced, f.point.len(), inputs);
        assert_eq!(sum, self.sum);
        // Even a grouped prover must satisfy the original ten-input verifier.
        let mut verifier = Verifier::new(&f.circuit, f.point.len(), self.sum).unwrap();
        for (i, &r) in f.point.iter().enumerate() {
            let g = prover.round_polynomial().unwrap();
            observe(i, &g);
            verifier.receive_round(g).unwrap();
            let challenge = black_box(r);
            verifier.bind(challenge).unwrap();
            prover.bind(challenge).unwrap();
        }
        (verifier.finish().unwrap(), prover.finish().unwrap())
    }

    fn proof(&self, method: Method, observe: impl FnMut(usize, &RoundPolynomial<Q>)) -> Q {
        let f = self.fixture;
        let (terminal, opened) = if matches!(method, Method::Simd(_)) && f.bits.len() == 8 {
            let bits: Vec<_> = f.bits.iter().collect();
            let rows = SelectorGroup::new(&bits).unwrap();
            let mixed = graph("mixed");
            let inputs = [Table::Bit(rows.sum()), self.tables[8], self.tables[9]];
            let (terminal, three) = self.play(method, &mixed, &inputs, observe);
            let mut original = rows
                .openings(&terminal.point, SelectorWeights::Blocks)
                .unwrap();
            assert_eq!(three[0], original.iter().fold(Q::ZERO, |s, &x| s + x));
            original.extend_from_slice(&three[1..]);
            (terminal, original)
        } else {
            self.play(method, &f.circuit, &self.tables, observe)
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
        "scale_simd" => Method::Simd(1),
        "scale_threads4" => Method::Simd(4),
        "scale_threads8" => Method::Simd(8),
        "scale_generic4" => Method::Generic4,
        _ => return,
    };
    for name in ["product", "cubic", "mixed", "extension", "mixed10"] {
        let mut group = flat_group(c, format!("sumcheck/scale_{name}"));
        for n in [16, 18, 20] {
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
