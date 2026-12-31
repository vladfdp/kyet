//! Timed complete proofs of large public arithmetic circuits.
#[allow(dead_code)]
#[path = "../../../../benches/common/mod.rs"]
mod common;
mod graph;
mod holdout;
use holdout::held_out;

use common::{Inputs, binary64, quadratic128};
use graph::{K, NAMES, circuit, stats};
use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{
    Circuit, CircuitOptions, CircuitPlan, Prover, RoundPolynomial, Table, Verifier, initial_claim,
};
use std::hint::black_box;
use std::time::Instant;

const SEED: u64 = 0x323d_4cb1_2900_09ae;
const BLOCKS: usize = 7;

struct Proof<'a> {
    c: &'a Circuit<Q>,
    inputs: &'a [Table<'a>],
    point: &'a [Q],
    openings: Vec<Q>,
    sum: Q,
    trace: Vec<RoundPolynomial<Q>>,
}

impl<'a> Proof<'a> {
    fn new(c: &'a Circuit<Q>, inputs: &'a [Table<'a>], point: &'a [Q]) -> Self {
        let n = point.len();
        // Tensor weights on the original cube, independent of any compiled folds.
        let mut weights = vec![Q::ONE; 1 << n];
        for (i, &r) in point.iter().enumerate() {
            for (j, w) in weights.iter_mut().enumerate() {
                *w *= if j & (1 << i) == 0 { Q::ONE + r } else { r };
            }
        }
        let openings: Vec<_> = inputs
            .iter()
            .map(|t| {
                weights
                    .iter()
                    .enumerate()
                    .fold(Q::ZERO, |s, (i, &w)| s + t.value(i) * w)
            })
            .collect();
        let sum = initial_claim(c, n, inputs).unwrap();
        let mut p = Prover::reference(c, n, inputs).unwrap();
        let mut trace = Vec::new();
        for &r in point {
            trace.push(p.round_polynomial().unwrap());
            p.bind(r).unwrap();
        }
        assert_eq!(p.finish().unwrap(), openings);
        Self {
            c,
            inputs,
            point,
            openings,
            sum,
            trace,
        }
    }
}

macro_rules! play {
    ($proof:expr, $prepared:expr, $check:expr) => {{
        let x = $proof;
        let (s, mut p) = $prepared;
        assert_eq!(s, x.sum);
        let mut v = Verifier::new(x.c, x.point.len(), s).unwrap();
        for (i, &r) in x.point.iter().enumerate() {
            let g = p.round_polynomial().unwrap();
            if $check {
                assert_eq!(g, x.trace[i]);
            }
            v.receive_round(g).unwrap();
            let r = black_box(r);
            v.bind(r).unwrap();
            p.bind(r).unwrap();
        }
        assert_eq!(p.finish().unwrap(), x.openings);
        let terminal = v.finish().unwrap();
        assert_eq!(terminal.point, x.point);
        terminal.check(x.c, black_box(&x.openings)).unwrap();
        terminal.value
    }};
}

// All clocks and allocations for setup outside this closure are excluded.
fn measure(id: &str, timed: bool, mut run: impl FnMut() -> Q) {
    black_box(run());
    if !timed {
        println!("{id}");
        return;
    }
    for block in 0..BLOCKS {
        let t = Instant::now();
        let mut reps = 0u64;
        let elapsed = loop {
            black_box(run());
            reps += 1;
            let ns = t.elapsed().as_nanos();
            if ns >= 1_000_000 {
                break ns;
            }
        };
        println!("{id}\t{block}\t{reps}\t{elapsed}");
    }
}

fn proof(x: &Proof<'_>, mode: &str, check: bool) -> Q {
    let c = x.c;
    let n = x.point.len();
    let t = black_box(x.inputs);
    let state = match mode {
        "reference" => (
            initial_claim(c, n, t).unwrap(),
            Prover::reference(c, n, t).unwrap(),
        ),
        "ordinary" => Prover::prepare(c, n, t).unwrap(),
        _ => unreachable!(),
    };
    play!(x, state, check)
}

fn options(mask: u8) -> CircuitOptions {
    CircuitOptions {
        cse: mask & 1 != 0,
        commute: mask & 2 != 0,
        factor: mask & 4 != 0,
        simplify: mask & 8 != 0,
        cost: mask & 16 != 0,
        // Bit 7 inverts the formerly shared filter for affine columns.
        materialize_cost: (mask & 16 != 0) ^ (mask & 128 != 0),
        demand: mask & 32 != 0,
        materialize: mask & 64 != 0,
    }
}

fn cold(x: &Proof<'_>, opts: CircuitOptions, check: bool) -> Q {
    let plan = CircuitPlan::new(black_box(x.c), x.point.len(), black_box(opts)).unwrap();
    play!(x, plan.prepare(black_box(x.inputs)).unwrap(), check)
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    for arg in &args {
        assert!(
            matches!(
                arg.as_str(),
                "--bench" | "--list" | "--test" | "--measure" | "--reverse"
            ),
            "unknown option {arg}"
        );
    }
    let has = |k: &str| args.iter().any(|a| a == k);
    let list = has("--list");
    let timed = has("--measure");
    assert!(!(timed && (list || has("--test"))));
    let reverse = has("--reverse");
    let suite = std::env::var("KYET_CIRCUIT_SUITE").unwrap_or_else(|_| "baseline".into());
    let mut cases = Vec::new();
    let holdout = suite == "holdout";
    let seed = if holdout { 0x7a21_6435_ccc1_e98b } else { SEED };
    let scales = if holdout {
        [(128, 12), (32, 16)]
    } else {
        [(32, 9), (128, 7)]
    };
    for (w, n) in scales {
        for name in NAMES {
            cases.push((name, w, n));
        }
    }
    let mut modes = vec![String::from("ordinary")];
    match suite.as_str() {
        "holdout" => {}
        "baseline" => modes.push("reference".into()),
        "rewrite" => modes.extend((0..32).map(|i| format!("cold{i:03}"))),
        "demand" => modes.extend([0, 32, 8, 40, 31, 63].map(|i| format!("cold{i:03}"))),
        "forms" => modes.extend([0, 64, 80, 31, 95, 63, 127].map(|i| format!("cold{i:03}"))),
        "full" | "policies" => {
            let count = if suite == "full" { 128 } else { 256 };
            for mode in ["cold", "hot", "compile"] {
                modes.extend((0..count).map(|i| format!("{mode}{i:03}")));
            }
        }
        _ => panic!("unknown suite"),
    }
    if reverse {
        cases.reverse();
        modes.reverse();
    }
    for (name, w, n) in cases {
        if holdout {
            let (cold, hot) = held_out(name);
            modes = vec![
                String::from("ordinary"),
                format!("cold{cold:03}"),
                format!("hot{hot:03}"),
            ];
            if reverse {
                modes.reverse();
            }
        }
        let c = circuit(name, w);
        let [g, live, depth, fan] = stats(&c);
        let d = c.degree_bound();
        let label = format!("{name}/{w}/{n}/{g}/{live}/{d}/{depth}/{fan}");
        if list {
            for mode in &modes {
                println!("{label}/{mode}");
            }
            continue;
        }
        let mut rng = Inputs::new(seed);
        let bits: Vec<_> = (0..K / 3)
            .map(|_| {
                Mle::from_evaluations(rng.table(1 << n, |r| F2::from(r.word() & 1 == 1))).unwrap()
            })
            .collect();
        let bases: Vec<_> = (0..K / 3)
            .map(|_| Mle::from_evaluations(rng.table(1 << n, binary64)).unwrap())
            .collect();
        let ext: Vec<_> = (0..K / 3)
            .map(|_| Mle::from_evaluations(rng.table(1 << n, quadratic128)).unwrap())
            .collect();
        let tables: Vec<_> = (0..K / 3)
            .flat_map(|i| {
                [
                    Table::Base(&bases[i]),
                    Table::Extension(&ext[i]),
                    Table::Bit(&bits[i]),
                ]
            })
            .collect();
        let point = rng.table(n, quadratic128);
        let x = Proof::new(&c, &tables, &point);
        for mode in &modes {
            let id = format!("{label}/{mode}");
            if let Some(mask) = mode.strip_prefix("cold") {
                let opts = options(mask.parse().unwrap());
                cold(&x, opts, true);
                measure(&id, timed, || cold(&x, opts, false));
                continue;
            }
            if let Some(mask) = mode.strip_prefix("hot") {
                let opts = options(mask.parse().unwrap());
                let plan = CircuitPlan::new(&c, n, opts).unwrap();
                play!(&x, plan.prepare(&tables).unwrap(), true);
                measure(&id, timed, || {
                    play!(
                        &x,
                        black_box(&plan).prepare(black_box(&tables)).unwrap(),
                        false
                    )
                });
                continue;
            }
            if let Some(mask) = mode.strip_prefix("compile") {
                let opts = options(mask.parse().unwrap());
                cold(&x, opts, true);
                measure(&id, timed, || {
                    drop(black_box(
                        CircuitPlan::new(black_box(&c), n, black_box(opts)).unwrap(),
                    ));
                    Q::ZERO
                });
                continue;
            }
            proof(&x, mode, true);
            measure(&id, timed, || proof(&x, mode, false));
        }
    }
}
