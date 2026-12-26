//! End-to-end equality-weighted products, including construction of equality weights.

use std::{cell::OnceCell, hint::black_box};

use crate::common::{Inputs, SEED, flat_group, quadratic128};
use criterion::{BenchmarkId, Criterion, Throughput};
use kyet_field::{Field, Quadratic128 as Q};
use kyet_polynomial::{
    MultilinearEvaluationPolynomial as Mle, MultilinearPoly, equality_hypercube, evaluate_equality,
};
use kyet_sumcheck::{
    Circuit, EqualityMode, EqualityProver, Prover, RoundPolynomial, Table, Verifier, initial_claim,
};

#[derive(Clone, Copy)]
enum Mode {
    Reference,
    Default,
    Hinted,
    Prepared,
    Structured(EqualityMode),
    StructuredPrepared(EqualityMode),
}

enum State<'a> {
    Dense(Prover<'a>),
    Structured(EqualityProver<'a>),
}

struct Fixture {
    circuit: Circuit<Q>,
    a: Mle<Q>,
    b: Mle<Q>,
    z: Vec<Q>,
    challenges: Vec<Q>,
    sum: Q,
    openings: [Q; 3],
}

impl Fixture {
    fn checked(n: usize, mode: Mode) -> Self {
        let mut rng = Inputs::new(SEED);
        let a = Mle::from_evaluations(rng.table(1 << n, quadratic128)).unwrap();
        let b = Mle::from_evaluations(rng.table(1 << n, quadratic128)).unwrap();
        let z = rng.table(n, quadratic128);
        let challenges = rng.table(n, quadratic128);
        // Only the initial sum can be obtained from the pointwise product's MLE.
        let sum = a.pointwise_mul(&b).unwrap().evaluate(&z).unwrap();
        let openings = [
            a.evaluate(&challenges).unwrap(),
            b.evaluate(&challenges).unwrap(),
            evaluate_equality(&z, &challenges).unwrap(),
        ];
        let f = Self {
            circuit: Circuit::from_products(3, &[(Q::ONE, &[0, 1, 2])]).unwrap(),
            a,
            b,
            z,
            challenges,
            sum,
            openings,
        };
        let mut reference = Vec::new();
        let mut candidate = Vec::new();
        f.proof(Mode::Reference, false, Some(&mut reference));
        f.proof(mode, false, Some(&mut candidate));
        assert_eq!(candidate, reference);
        f
    }

    fn proof(
        &self,
        mode: Mode,
        supplied: bool,
        mut trace: Option<&mut Vec<RoundPolynomial<Q>>>,
    ) -> Q {
        let n = self.z.len();
        let dense;
        let columns;
        let (mut prover, sum) = match mode {
            Mode::StructuredPrepared(method) => {
                let (sum, p) = EqualityProver::prepare(&self.a, &self.b, &self.z, method).unwrap();
                (State::Structured(p), sum)
            }
            Mode::Structured(method) => {
                let p = EqualityProver::new(&self.a, &self.b, &self.z, method).unwrap();
                let sum = if supplied {
                    black_box(self.sum)
                } else {
                    p.sum()
                };
                (State::Structured(p), sum)
            }
            Mode::Reference | Mode::Default | Mode::Hinted | Mode::Prepared => {
                dense = Mle::from_evaluations(equality_hypercube(&self.z).unwrap()).unwrap();
                columns = [
                    Table::Extension(&self.a),
                    Table::Extension(&self.b),
                    Table::Extension(&dense),
                ];
                let (sum, p) = if matches!(mode, Mode::Prepared) {
                    Prover::prepare(&self.circuit, n, &columns).unwrap()
                } else {
                    let sum = if supplied {
                        black_box(self.sum)
                    } else {
                        initial_claim(&self.circuit, n, &columns).unwrap()
                    };
                    let p = match mode {
                        Mode::Reference => Prover::reference(&self.circuit, n, &columns),
                        Mode::Hinted => Prover::with_claim(&self.circuit, n, &columns, sum),
                        Mode::Default => Prover::new(&self.circuit, n, &columns),
                        Mode::Structured(_) | Mode::StructuredPrepared(_) | Mode::Prepared => {
                            unreachable!()
                        }
                    }
                    .unwrap();
                    (sum, p)
                };
                (State::Dense(p), sum)
            }
        };
        if trace.is_some() {
            assert_eq!(sum, self.sum);
        }
        let mut v = Verifier::new(&self.circuit, n, sum).unwrap();
        for &r in &self.challenges {
            let g = match &mut prover {
                State::Dense(p) => p.round_polynomial(),
                State::Structured(p) => p.round_polynomial(),
            }
            .unwrap();
            if let Some(messages) = &mut trace {
                messages.push(g.clone());
            }
            v.receive_round(g).unwrap();
            let challenge = black_box(r);
            v.bind(challenge).unwrap();
            match &mut prover {
                State::Dense(p) => p.bind(challenge),
                State::Structured(p) => p.bind(challenge),
            }
            .unwrap();
        }
        let values = match prover {
            State::Dense(p) => p.finish(),
            State::Structured(p) => p.finish(),
        }
        .unwrap();
        if trace.is_some() {
            assert_eq!(values, self.openings);
        }
        black_box(values);
        let claim = v.finish().unwrap();
        claim
            .check(&self.circuit, black_box(&self.openings))
            .unwrap();
        claim.value
    }
}

/// Registers only the equality workloads for the selected execution mode.
pub fn benchmarks(c: &mut Criterion) {
    let mode = match std::env::var("KYET_SUMCHECK")
        .as_deref()
        .unwrap_or("reference")
    {
        "reference" => Mode::Reference,
        "default" => Mode::Default,
        "prepared" => Mode::Prepared,
        "eq_split_prepare" => Mode::StructuredPrepared(EqualityMode::Split),
        "eq_stream_prepare" => Mode::StructuredPrepared(EqualityMode::Stream),
        "with_claim" => Mode::Hinted,
        "eq_split" => Mode::Structured(EqualityMode::Split),
        "eq_stream" => Mode::Structured(EqualityMode::Stream),
        _ => return,
    };
    let mut group = flat_group(c, "sumcheck/equality");
    for n in [8, 12, 16, 18] {
        let fixture = OnceCell::new();
        group.throughput(Throughput::Elements(1 << n));
        for (stage, supplied) in [("total", false), ("supplied", true)] {
            if supplied && matches!(mode, Mode::Prepared | Mode::StructuredPrepared(_)) {
                continue;
            }
            group.bench_function(BenchmarkId::new(stage, n), |b| {
                let f = fixture.get_or_init(|| Fixture::checked(n, mode));
                b.iter(|| black_box(f).proof(mode, supplied, None));
            });
        }
    }
    group.finish();
}
