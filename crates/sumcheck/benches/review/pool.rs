//! Scoped versus persistent workers, including creation, joins and verification.

use super::{Inputs, SEED, binary64, enabled, measure, quadratic128, wanted};
use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{
    Circuit, CompressedRound, Direct, Gate::*, Prover, Table, Verifier, initial_claim,
};
use std::{cell::OnceCell, hint::black_box};

struct Fixture {
    bit: Mle<F2>,
    base: [Mle<B>; 3],
    ext: [Mle<Q>; 3],
    point: Vec<Q>,
}

impl Fixture {
    // Keep the dense benchmark's draw order, including unused columns.
    fn new(n: usize, seed: u64) -> Self {
        let mut random = Inputs::new(seed);
        let bit =
            Mle::from_evaluations(random.table(1 << n, |r| F2::from(r.word() & 1 == 1))).unwrap();
        let base =
            std::array::from_fn(|_| Mle::from_evaluations(random.table(1 << n, binary64)).unwrap());
        let ext = std::array::from_fn(|_| {
            Mle::from_evaluations(random.table(1 << n, quadratic128)).unwrap()
        });
        let point = random.table(n, quadratic128);
        Self {
            bit,
            base,
            ext,
            point,
        }
    }

    fn statement(&self, shape: &str) -> (Circuit<Q>, Vec<Table<'_>>) {
        let [a, b, c] = self.base.each_ref().map(Table::Base);
        let (tables, ids) = match shape {
            "square" => (vec![a], &[0, 0][..]),
            "product" => (vec![a, b], &[0, 1][..]),
            "cubic" => (vec![a, b, c], &[0, 1, 2][..]),
            "mixed" | "affine" => (
                vec![Table::Bit(&self.bit), a, Table::Extension(&self.ext[0])],
                &[0, 1, 2][..],
            ),
            _ => unreachable!(),
        };
        let c = if shape == "affine" {
            let k = Q::new(B::ONE, B::ONE);
            Circuit::new(
                3,
                vec![
                    Input(0),
                    Input(1),
                    Input(2),
                    Mul(0, 1),
                    Mul(3, 2),
                    Constant(k),
                    Mul(4, 5),
                    Constant(k),
                    Add(7, 6),
                ],
                8,
            )
            .unwrap()
        } else {
            Circuit::from_products(tables.len(), &[(Q::ONE, ids)]).unwrap()
        };
        (c, tables)
    }
}

pub(super) fn run() {
    grid("pool/", SEED, false);
}

pub(super) fn confirm() {
    grid("poolconfirm/", 0xa43d_81bc_27e9_f065, true);
}

fn grid(prefix: &str, seed: u64, reverse_all: bool) {
    if !wanted(prefix) {
        return;
    }
    let mut sizes = [8, 16, 18, 20];
    let mut shapes = ["product", "cubic", "mixed", "affine", "square"];
    let mut order = ["pooled", "scoped"];
    let reverse = std::env::args().any(|a| a == "--reverse");
    // The original grid swaps only the schedules in each pair. The held-out
    // grid reverses the outer dimensions and each shape's complete case list.
    if reverse && reverse_all {
        sizes.reverse();
        shapes.reverse();
    } else if reverse {
        order.reverse();
    }
    for n in sizes {
        let fixture = OnceCell::new();
        for shape in shapes {
            let mut cases = Vec::new();
            for count in [2, 4, 8] {
                for cutoff in [256, 2048, 8192] {
                    for packet in ["full", "compressed"] {
                        for mode in order {
                            let id =
                                format!("{prefix}{shape}/{count}/{cutoff}/{packet}/{mode}/{n}");
                            if enabled(&id) {
                                cases.push((id, count, cutoff, packet, mode));
                            }
                        }
                    }
                }
            }
            if cases.is_empty() {
                continue;
            }
            if reverse && reverse_all {
                cases.reverse();
            }
            let f = fixture.get_or_init(|| Fixture::new(n, seed));
            let (c, tables) = f.statement(shape);
            let sum = initial_claim(&c, n, &tables).unwrap();
            let openings: Vec<_> = tables
                .iter()
                .map(|t| {
                    Mle::from_evaluations((0..1 << n).map(|i| t.value(i)).collect())
                        .unwrap()
                        .evaluate(&f.point)
                        .unwrap()
                })
                .collect();
            let mut reference = Prover::reference(&c, n, &tables).unwrap();
            let trace: Vec<_> = f
                .point
                .iter()
                .map(|&r| {
                    let g = reference.round_polynomial().unwrap();
                    reference.bind(r).unwrap();
                    g
                })
                .collect();
            assert_eq!(reference.finish().unwrap(), openings);
            for (id, count, cutoff, packet, mode) in cases {
                // Both paths time complete proof construction. Only the preflight
                // compares each message against the full-convolution transcript.
                macro_rules! play {
                    ($prepare:ident, $check:expr) => {{
                        let (s, mut prover) =
                            Prover::$prepare(&c, n, &tables, Direct::Simd, count, cutoff).unwrap();
                        assert_eq!(s, sum);
                        let mut verifier = Verifier::new(&c, n, sum).unwrap();
                        for (i, &r) in f.point.iter().enumerate() {
                            let g = prover.round_polynomial().unwrap();
                            if $check {
                                assert_eq!(g, trace[i], "{id}");
                            }
                            if packet == "full" {
                                verifier.receive_round(g).unwrap();
                            } else {
                                let encoded =
                                    CompressedRound::encode(&g, c.degree_bound()).unwrap();
                                verifier.receive_compressed(encoded).unwrap();
                            }
                            let r = black_box(r);
                            verifier.bind(r).unwrap();
                            prover.bind(r).unwrap();
                        }
                        assert_eq!(prover.finish().unwrap(), openings);
                        let terminal = verifier.finish().unwrap();
                        assert_eq!(terminal.point, f.point);
                        terminal.check(&c, black_box(&openings)).unwrap();
                        terminal.value
                    }};
                }
                let proof = |check| {
                    if mode == "pooled" {
                        play!(prepare_pooled, check)
                    } else {
                        play!(prepare_direct_parallel, check)
                    }
                };
                proof(true);
                measure(&id, || proof(false));
            }
        }
    }
}
