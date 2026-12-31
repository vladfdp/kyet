//! Static circuit-plan counts for the 20 benchmark fixtures and 256 masks.
//! Build with rustc --edition=2024 -O and --extern for kyet_field and
//! kyet_sumcheck from the same revision. The output is tab-separated.
//!
//! Products count extension multiplications or squares for one Boolean suffix.
//! Slots count extension elements in coefficient scratch, including the zero
//! slot of each demand plan. Measure elapsed time and peak heap separately.
//! Counts exclude input pairs, the accumulator, allocations, preparation of
//! affine columns, folding, terminal openings and verification. A constant
//! result can bypass entire rounds, so avoid extrapolating to whole proofs.

use graph::{K, NAMES, circuit, stats};
use kyet_field::Quadratic128 as Q;
use kyet_sumcheck::{Circuit, CircuitOptions, CircuitPlan, Gate::*};

#[path = "../../crates/sumcheck/benches/circuits/graph.rs"]
mod graph;

const DEMAND: usize = 32;
const MATERIALIZE: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Counts {
    gates: usize,
    first: (usize, usize),
    later: (usize, usize),
    columns: usize,
}

fn counts(c: &Circuit<Q>, n: usize, mask: usize) -> Counts {
    let options = CircuitOptions {
        cse: mask & 1 != 0,
        commute: mask & 2 != 0,
        factor: mask & 4 != 0,
        simplify: mask & 8 != 0,
        cost: mask & 16 != 0,
        // Bit 7 inverts the formerly shared filter for affine columns.
        materialize_cost: (mask & 16 != 0) ^ (mask & 128 != 0),
        demand: mask & DEMAND != 0,
        materialize: mask & MATERIALIZE != 0,
    };
    let plan = CircuitPlan::new(c, n, options).unwrap();
    Counts {
        gates: plan.gate_count(),
        first: plan.round_work(false),
        later: plan.round_work(true),
        columns: plan.materialized_columns(),
    }
}

// Independently derive full schoolbook work from the public gate list.
// With all switches off the dense evaluator includes unreachable gates.
fn schoolbook(c: &Circuit<Q>) -> (usize, usize) {
    let mut widths: Vec<usize> = Vec::new();
    let mut products = 0;
    for &gate in c.gates() {
        let width = match gate {
            Input(_) => 2,
            Constant(_) => 1,
            Add(a, b) => widths[a].max(widths[b]),
            Mul(a, b) => {
                products += widths[a] * widths[b];
                widths[a] + widths[b] - 1
            }
        };
        widths.push(width);
    }
    assert_eq!(widths[c.output()], c.degree_bound() + 1);
    (products, widths.iter().sum())
}

fn check(name: &str, w: usize, n: usize, c: &Circuit<Q>, plans: &[Counts; 256]) {
    assert_eq!(plans[0].gates, c.gates().len());
    assert_eq!(plans[0].first, schoolbook(c));
    assert_eq!(plans[0], plans[16]); // Cost alone has no rewrite to filter.
    for (mask, &p) in plans.iter().enumerate() {
        assert!((1..=2 * c.gates().len()).contains(&p.gates));
        assert!(p.columns <= p.gates);
        assert!(p.columns * (1usize << n) * size_of::<Q>() <= 64 << 20);
        if mask & MATERIALIZE == 0 {
            assert_eq!(p.columns, 0);
        } else {
            let original = plans[mask ^ MATERIALIZE];
            assert!(p.gates <= original.gates);
            if p.columns == 0 {
                assert_eq!(p, original);
            }
        }
        if mask & DEMAND == 0 {
            assert_eq!(p.first, p.later);
            assert!(p.first.1 >= p.gates);
        } else {
            let dense = plans[mask ^ DEMAND];
            assert_eq!((p.gates, p.columns), (dense.gates, dense.columns));
            assert!(p.later.0 <= p.first.0 && p.first.0 <= dense.first.0);
            assert!(p.later.1 <= p.first.1 && p.first.1 <= dense.first.1 + 1);
        }
    }

    // Check nontrivial identities independently of the plan's cost model.
    let sparse = plans[DEMAND];
    match name {
        "grid" => {
            // Each ABC uses 4+6 products initially, then 4+4. The internal
            // AB keeps all three powers, even when ABC omits its linear term.
            let side: usize = if w == 32 { 5 } else { 8 };
            let terms = side.pow(3);
            let inputs = 6 * side;
            assert_eq!(
                sparse.first,
                (10 * terms, inputs + 7 * terms + 4 * (terms - 1) + 1)
            );
            assert_eq!(
                sparse.later,
                (8 * terms, inputs + 6 * terms + 3 * (terms - 1) + 1)
            );
        }
        "powers" => {
            // One scaling and two to four sparse squares per summand.
            let products = (0..w).map(|j| 2 * (1 + 2 + j % 3)).sum::<usize>();
            assert_eq!(sparse.first.0, products);
            assert_eq!(sparse.first, sparse.later);
        }
        "affine" => {
            // Four reused forms and w shifted inputs leave w quadratic
            // products and w-1 additions in the residual circuit.
            let cut = plans[MATERIALIZE];
            assert_eq!(cut.columns, 4 + w);
            assert_eq!(cut.gates, 3 * w + 3);
            assert_eq!(cut.first, (4 * w, 8 * w + 5));
        }
        _ => {}
    }
}

fn main() {
    println!(
        "shape\tw\tn\tmask\tgates\tlive_gates\tdegree\tdepth\tfanout\tplan_gates\t\
         first_products\tfirst_slots\tlater_products\tlater_slots\tmaterialized_columns"
    );
    let mut rows = 0;
    for (w, n) in [(32, 9), (128, 7)] {
        for name in NAMES {
            let c = circuit(name, w);
            assert_eq!(c.input_count(), K);
            let [g, live, depth, fan] = stats(&c);
            let d = c.degree_bound();
            let plans = std::array::from_fn(|mask| counts(&c, n, mask));
            check(name, w, n, &c, &plans);
            for (mask, p) in plans.into_iter().enumerate() {
                println!(
                    "{name}\t{w}\t{n}\t{mask}\t{g}\t{live}\t{d}\t{depth}\t{fan}\t{}\t{}\t{}\t{}\t{}\t{}",
                    p.gates, p.first.0, p.first.1, p.later.0, p.later.1, p.columns
                );
                rows += 1;
            }
        }
    }
    assert_eq!(rows, 5120);
}
