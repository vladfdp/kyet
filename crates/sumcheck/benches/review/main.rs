//! Matched comparisons of automatic dispatch and structured provers.
#[allow(dead_code)]
#[path = "../../../../benches/common/mod.rs"]
mod common;
mod pool;
mod storage;

use common::{Inputs, SEED, binary64, quadratic128};
use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{
    Circuit, CompressedRound, Direct, Gate::*, Prover, Table, Verifier, direct_claim, initial_claim,
};
use std::hint::black_box;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

fn filters() -> &'static str {
    static FILTER: OnceLock<String> = OnceLock::new();
    FILTER.get_or_init(|| std::env::var("KYET_CASES").unwrap_or_default())
}

// Registration and measurement run on the caller. Check every requested
// prefix, including a typo in a list that also contains valid filters.
fn unmatched() -> &'static Mutex<Vec<&'static str>> {
    static MISSING: OnceLock<Mutex<Vec<&'static str>>> = OnceLock::new();
    MISSING.get_or_init(|| {
        let prefixes: Vec<_> = filters().split(',').collect();
        assert!(
            filters().is_empty() || !prefixes.contains(&""),
            "empty KYET_CASES prefix"
        );
        Mutex::new(prefixes)
    })
}

fn enabled(id: &str) -> bool {
    filters().split(',').any(|prefix| id.starts_with(prefix))
}

// Average complete invocations over each block. Keep all ten observations.
fn measure<T>(id: &str, mut run: impl FnMut() -> T) {
    if !enabled(id) {
        return;
    }
    unmatched().lock().unwrap().retain(|p| !id.starts_with(p));
    black_box(run());
    if !std::env::args().any(|a| a == "--measure") {
        println!("{id}");
        return;
    }
    for i in 0..10 {
        let start = Instant::now();
        let mut count = 0u64;
        let elapsed = loop {
            black_box(run());
            count += 1;
            let ns = start.elapsed().as_nanos();
            if ns >= 1_000_000 {
                break ns;
            }
        };
        println!("{id}\t{i}\t{count}\t{elapsed}");
    }
}

fn wanted(group: &str) -> bool {
    filters()
        .split(',')
        .any(|prefix| group.starts_with(prefix) || prefix.starts_with(group))
}

fn dense(n: usize) {
    let mut random = Inputs::new(SEED);
    let bit = Mle::from_evaluations(random.table(1 << n, |r| F2::from(r.word() & 1 == 1))).unwrap();
    let base: [_; 3] =
        std::array::from_fn(|_| Mle::from_evaluations(random.table(1 << n, binary64)).unwrap());
    let ext: [_; 3] =
        std::array::from_fn(|_| Mle::from_evaluations(random.table(1 << n, quadratic128)).unwrap());
    let point = random.table(n, quadratic128);
    let [a, b, c] = base.each_ref().map(Table::Base);
    let [x, y, z] = ext.each_ref().map(Table::Extension);
    let k = Q::new(B::ONE, B::ONE);
    for (name, tables, ids) in [
        ("square", vec![a], vec![0, 0]),
        ("ext_square", vec![x], vec![0, 0]),
        ("bit_square", vec![Table::Bit(&bit)], vec![0, 0]),
        ("product", vec![a, b], vec![0, 1]),
        ("cubic", vec![a, b, c], vec![0, 1, 2]),
        ("mixed", vec![Table::Bit(&bit), a, x], vec![0, 1, 2]),
        ("extension", vec![x, y, z], vec![0, 1, 2]),
    ] {
        if !wanted(&format!("dense/{name}/")) {
            continue;
        }
        let openings: Vec<_> = tables
            .iter()
            .map(|t| {
                Mle::from_evaluations((0..1 << n).map(|i| t.value(i)).collect())
                    .unwrap()
                    .evaluate(&point)
                    .unwrap()
            })
            .collect();
        for (wrap, scale, offset) in [
            ("plain", Q::ONE, Q::ZERO),
            ("offset", Q::ONE, k),
            ("scale", k, Q::ZERO),
            ("both", k, k),
        ] {
            let mut gates: Vec<_> = (0..tables.len()).map(Input).collect();
            let mut root = ids[0];
            for &id in &ids[1..] {
                gates.push(Mul(root, id));
                root = gates.len() - 1;
            }
            if scale != Q::ONE {
                gates.push(Constant(scale));
                gates.push(Mul(root, root + 1));
                root += 2;
            }
            if offset != Q::ZERO {
                gates.push(Constant(offset));
                gates.push(Add(root + 1, root));
                root += 2;
            }
            let circuit = Circuit::new(tables.len(), gates, root).unwrap();
            let sum = initial_claim(&circuit, n, &tables).unwrap();
            assert_eq!(direct_claim(&circuit, n, &tables).unwrap(), sum);
            let mut reference = Prover::reference(&circuit, n, &tables).unwrap();
            let trace: Vec<_> = point
                .iter()
                .map(|&r| {
                    let g = reference.round_polynomial().unwrap();
                    reference.bind(r).unwrap();
                    g
                })
                .collect();
            assert_eq!(reference.finish().unwrap(), openings);
            for mode in ["prepare", "claim", "simd"] {
                for workers in [1, 4] {
                    for packet in ["full", "compressed"] {
                        let id = format!("dense/{name}/{wrap}/{mode}/{workers}/{packet}/{n}");
                        if !enabled(&id) {
                            continue;
                        }
                        let run = |check| {
                            let (s, mut p) = match (mode, workers) {
                                ("prepare", 1) => Prover::prepare(&circuit, n, &tables).unwrap(),
                                ("prepare", _) => {
                                    Prover::prepare_parallel(&circuit, n, &tables, workers).unwrap()
                                }
                                ("claim", _) => {
                                    let claim = direct_claim(&circuit, n, &tables).unwrap();
                                    let p =
                                        Prover::with_claim(&circuit, n, &tables, claim).unwrap();
                                    (
                                        claim,
                                        if workers == 1 {
                                            p
                                        } else {
                                            p.with_workers(workers).unwrap()
                                        },
                                    )
                                }
                                (_, 1) => {
                                    Prover::prepare_direct(&circuit, n, &tables, Direct::Simd)
                                        .unwrap()
                                }
                                _ => Prover::prepare_direct_parallel(
                                    &circuit,
                                    n,
                                    &tables,
                                    Direct::Simd,
                                    workers,
                                    2048,
                                )
                                .unwrap(),
                            };
                            assert_eq!(s, sum);
                            let mut v = Verifier::new(&circuit, n, sum).unwrap();
                            for (i, &r) in point.iter().enumerate() {
                                let g = p.round_polynomial().unwrap();
                                if check {
                                    assert_eq!(g, trace[i], "{id}");
                                }
                                if packet == "full" {
                                    v.receive_round(g).unwrap();
                                } else {
                                    v.receive_compressed(
                                        CompressedRound::encode(&g, circuit.degree_bound())
                                            .unwrap(),
                                    )
                                    .unwrap();
                                }
                                let r = black_box(r);
                                v.bind(r).unwrap();
                                p.bind(r).unwrap();
                            }
                            assert_eq!(p.finish().unwrap(), openings);
                            v.finish()
                                .unwrap()
                                .check(&circuit, black_box(&openings))
                                .unwrap();
                        };
                        run(true);
                        measure(&id, || run(false));
                    }
                }
            }
        }
    }
}

fn dead() {
    let mut rng = Inputs::new(SEED);
    let [a, b]: [_; 2] =
        std::array::from_fn(|_| Mle::from_evaluations(rng.table(1024, quadratic128)).unwrap());
    let tables = [Table::Extension(&a), Table::Extension(&b)];
    let point = rng.table(10, quadratic128);
    let openings = [a.evaluate(&point).unwrap(), b.evaluate(&point).unwrap()];
    for depth in [0, 4, 9] {
        let mut gates = vec![Input(0), Input(1)];
        for i in 0..2 * depth {
            gates.push(Mul(i, i));
        }
        if depth > 0 {
            gates.push(Mul(2 * depth, 2 * depth + 1));
        }
        gates.push(Add(0, 1));
        let root = gates.len() - 1;
        let c = Circuit::new(2, gates, root).unwrap();
        let sum = initial_claim(&c, 10, &tables).unwrap();
        let simple = Circuit::new(2, vec![Input(0), Input(1), Add(0, 1)], 2).unwrap();
        let mut reference = Prover::new(&simple, 10, &tables).unwrap();
        let trace: Vec<_> = point
            .iter()
            .map(|&r| {
                let g = reference.round_polynomial().unwrap();
                reference.bind(r).unwrap();
                g
            })
            .collect();
        measure(&format!("dead/{depth}/10"), || {
            let (s, mut p) = Prover::prepare(&c, 10, &tables).unwrap();
            assert_eq!(s, sum);
            for (&r, expected) in point.iter().zip(&trace) {
                assert_eq!(&p.round_polynomial().unwrap(), expected);
                p.bind(black_box(r)).unwrap();
            }
            assert_eq!(p.finish().unwrap(), openings);
        });
    }
}
fn main() {
    let missing = unmatched();
    if wanted("dead/") {
        dead();
    }
    for n in [8, 16, 18] {
        dense(n);
    }
    storage::run();
    pool::run();
    pool::confirm();
    let missing = missing.lock().unwrap();
    assert!(
        missing.is_empty(),
        "unknown KYET_CASES prefixes: {missing:?}"
    );
}
