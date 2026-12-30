//! Four separate product statements versus one weighted sumcheck.

use std::{cell::OnceCell, hint::black_box};

use crate::common::{self, Inputs, SEED, binary64, quadratic128};
use criterion::{BenchmarkId, Criterion, Throughput};
use kyet_field::{Binary64 as B, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{
    Batch, Circuit, Gate::*, Prover, RoundPolynomial, Table, Verifier, initial_claim,
};

const PRODUCTS: usize = 4;
type Claims = [(usize, Q); PRODUCTS];

#[derive(Clone, Copy)]
enum Mode {
    Convolution,
    Serial,
    Weighted,
    Factored,
    Dots,
}

struct Fixture {
    columns: Vec<Mle<B>>,
    pairs: [[usize; 2]; PRODUCTS],
    serial: Circuit<Q>,
    graph: Circuit<Q>,
    weights: [Q; PRODUCTS],
    point: Vec<Q>,
    openings: Vec<Q>,
}

impl Fixture {
    fn new(n: usize, shared: bool) -> Self {
        let k = if shared { PRODUCTS + 1 } else { 2 * PRODUCTS };
        let pairs = std::array::from_fn(|i| {
            if shared {
                [0, i + 1]
            } else {
                [2 * i, 2 * i + 1]
            }
        });
        let mut gates: Vec<_> = (0..k).map(Input).collect();
        gates.extend(pairs.map(|[a, b]| Mul(a, b)));
        let graph = Circuit::new(k, gates, k).unwrap();
        let serial = Circuit::new(2, vec![Input(0), Input(1), Mul(0, 1)], 2).unwrap();
        let mut rng = Inputs::new(SEED);
        let columns: Vec<_> = (0..k)
            .map(|_| Mle::from_evaluations(rng.table(1 << n, binary64)).unwrap())
            .collect();
        // Reproducible verifier coins for benchmarking only.
        let weights = std::array::from_fn(|_| quadratic128(&mut rng));
        let point = rng.table(n, quadratic128);
        let openings = columns
            .iter()
            .map(|t| t.evaluate_ext(&point).unwrap())
            .collect();
        Self {
            columns,
            pairs,
            serial,
            graph,
            weights,
            point,
            openings,
        }
    }

    fn claims(&self, columns: &[Table<'_>]) -> Claims {
        std::array::from_fn(|i| {
            let pair = self.pairs[i].map(|j| columns[j]);
            let sum = initial_claim(&self.serial, self.point.len(), &pair).unwrap();
            (columns.len() + i, sum)
        })
    }

    fn direct_claims(&self, columns: &[Table<'_>]) -> Claims {
        std::array::from_fn(|i| {
            let pair = self.pairs[i].map(|j| columns[j]);
            let sum = kyet_sumcheck::direct_claim(&self.serial, self.point.len(), &pair).unwrap();
            (columns.len() + i, sum)
        })
    }

    // Only the untimed validation instantiates the trace collection and opening assertions.
    fn run<const CHECK: bool>(
        &self,
        mode: Mode,
        columns: &[Table<'_>],
        claims: &Claims,
        mut observe: impl FnMut(usize, usize, &RoundPolynomial<Q>),
    ) {
        let n = self.point.len();
        let mut play = |i, mut p: Prover<'_>, mut v: Verifier<Q>, openings: &[Q]| {
            for (round, &r) in self.point.iter().enumerate() {
                let g = p.round_polynomial().unwrap();
                observe(i, round, &g);
                v.receive_round(g).unwrap();
                let challenge = black_box(r);
                v.bind(challenge).unwrap();
                p.bind(challenge).unwrap();
            }
            let actual = black_box(p.finish().unwrap());
            if CHECK {
                assert_eq!(actual, openings);
            }
            v.finish().unwrap()
        };
        match mode {
            Mode::Convolution | Mode::Serial => {
                for (i, &(_, sum)) in claims.iter().enumerate() {
                    let pair = self.pairs[i].map(|j| columns[j]);
                    let openings = self.pairs[i].map(|j| self.openings[j]);
                    let p = if matches!(mode, Mode::Convolution) {
                        Prover::reference(&self.serial, n, &pair)
                    } else {
                        Prover::with_claim(&self.serial, n, &pair, sum)
                    }
                    .unwrap();
                    let v = Verifier::new(&self.serial, n, sum).unwrap();
                    play(i, p, v, &openings)
                        .check(&self.serial, black_box(&openings))
                        .unwrap();
                }
            }
            Mode::Dots => {
                let fixed = Batch::new(&self.graph, n, claims).unwrap();
                let products = fixed.combine_products(black_box(&self.weights)).unwrap();
                let statement = products.statement();
                let mut p = products.prover(columns).unwrap();
                let mut v = statement.verifier().unwrap();
                for (round, &r) in self.point.iter().enumerate() {
                    let g = p.round_polynomial().unwrap();
                    observe(0, round, &g);
                    v.receive_round(g).unwrap();
                    let challenge = black_box(r);
                    v.bind(challenge).unwrap();
                    p.bind(challenge).unwrap();
                }
                let actual = black_box(p.finish().unwrap());
                if CHECK {
                    assert_eq!(actual, self.openings);
                }
                statement
                    .check(&v.finish().unwrap(), black_box(&self.openings))
                    .unwrap();
            }
            Mode::Weighted | Mode::Factored => {
                let fixed = Batch::new(&self.graph, n, claims).unwrap();
                let weights = black_box(&self.weights);
                let combined = match mode {
                    Mode::Factored => fixed.combine_factored(weights),
                    _ => fixed.combine(weights),
                }
                .unwrap();
                let p = combined.prover(columns).unwrap();
                let v = combined.verifier().unwrap();
                let terminal = play(0, p, v, &self.openings);
                combined
                    .check(&terminal, black_box(&self.openings))
                    .unwrap();
            }
        }
    }

    fn validate(&self, columns: &[Table<'_>], claims: &Claims) {
        let mut expected = vec![[Q::ZERO; 3]; self.point.len()];
        let mut separate = vec![vec![RoundPolynomial::zero(); self.point.len()]; PRODUCTS];
        self.run::<true>(Mode::Convolution, columns, claims, |i, round, g| {
            separate[i][round] = g.clone();
            for (c, &value) in expected[round].iter_mut().zip(g.coefficients()) {
                *c += self.weights[i] * value;
            }
        });
        self.run::<true>(Mode::Serial, columns, claims, |i, round, g| {
            assert_eq!(g, &separate[i][round]);
        });
        for mode in [Mode::Weighted, Mode::Factored, Mode::Dots] {
            self.run::<true>(mode, columns, claims, |_, round, g| {
                assert_eq!(
                    *g,
                    RoundPolynomial::from_coefficients(expected[round].to_vec())
                );
            });
        }
    }
}

/// Registers seeded four-claim serial, weighted and common-factor comparisons.
pub fn benchmarks(c: &mut Criterion) {
    let mode = match std::env::var("KYET_SUMCHECK")
        .as_deref()
        .unwrap_or("reference")
    {
        "reference" => Mode::Serial,
        "batch" => Mode::Weighted,
        "factored_batch" => Mode::Factored,
        "dots" => Mode::Dots,
        other => panic!("unsupported batch benchmark mode {other}"),
    };
    for (name, shared) in [("batch_shared", true), ("batch_disjoint", false)] {
        let mut group = common::flat_group(c, format!("sumcheck/{name}"));
        for n in [8, 12, 16] {
            group.throughput(Throughput::Elements(1 << n));
            let fixture = OnceCell::new();
            let checked = OnceCell::new();
            for stage in ["total", "supplied"] {
                group.bench_function(BenchmarkId::new(stage, n), |b| {
                    let f = fixture.get_or_init(|| Fixture::new(n, shared));
                    let (columns, supplied) = checked.get_or_init(|| {
                        let columns: Vec<_> = f.columns.iter().map(Table::Base).collect();
                        let claims = f.claims(&columns);
                        f.validate(&columns, &claims);
                        (columns, claims)
                    });
                    b.iter(|| {
                        let columns = black_box(columns.as_slice());
                        let claims = if stage == "total" {
                            f.claims(columns)
                        } else {
                            black_box(*supplied)
                        };
                        f.run::<false>(mode, columns, &claims, |_, _, _| {});
                    });
                });
            }
        }
        group.finish();
    }
}

/// Compare four independent claim scans before the same serial or batched proof.
pub fn claim_benchmarks(c: &mut Criterion) {
    let (mode, direct) = match std::env::var("KYET_SUMCHECK")
        .as_deref()
        .unwrap_or("reference")
    {
        "reference" => (Mode::Convolution, false),
        "serial" => (Mode::Serial, false),
        "serial_direct_sum" => (Mode::Serial, true),
        "batch" => (Mode::Weighted, false),
        "batch_direct_sum" => (Mode::Weighted, true),
        "factored_batch" => (Mode::Factored, false),
        "factored_batch_direct_sum" => (Mode::Factored, true),
        "dots" => (Mode::Dots, false),
        "dots_direct_sum" => (Mode::Dots, true),
        other if other.ends_with("_direct_sum") => panic!("unknown sumcheck configuration {other}"),
        _ => return,
    };
    for (name, shared) in [("shared", true), ("disjoint", false)] {
        let mut group = common::flat_group(c, format!("sumcheck/claimbatch_{name}"));
        for n in [8, 12, 16, 18] {
            group.throughput(Throughput::Elements(1 << n));
            let fixture = OnceCell::new();
            let checked = OnceCell::new();
            group.bench_function(BenchmarkId::new("total", n), |b| {
                let f = fixture.get_or_init(|| Fixture::new(n, shared));
                let columns = checked.get_or_init(|| {
                    let columns: Vec<_> = f.columns.iter().map(Table::Base).collect();
                    let expected = f.claims(&columns);
                    assert_eq!(f.direct_claims(&columns), expected);
                    f.validate(&columns, &expected);
                    columns
                });
                b.iter(|| {
                    let columns = black_box(columns.as_slice());
                    let sums = if direct {
                        f.direct_claims(columns)
                    } else {
                        f.claims(columns)
                    };
                    f.run::<false>(mode, columns, &sums, |_, _, _| {});
                });
            });
        }
        group.finish();
    }
}
