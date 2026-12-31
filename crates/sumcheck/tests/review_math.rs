//! Independent shift/reduce arithmetic, prefix weights and generated transcripts.
//! For the earlier prover tests, debug runs a small sample. Release exhausts 384 switches on 24 graphs,
//! then samples ten configurations each on another 296 graphs.

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{
    Batch, Circuit, CompressedRound, Direct, EqualityMode, EqualityProver, FormMode, FormProver,
    Gate::*, MaskDelay, MaskedProver, Options, PackedBits, ProductKernel, Prover, RoundPolynomial,
    Source, StreamingProver, Table, Verifier, direct_claim, initial_claim,
};

const Z: Q = Q::ZERO;
const O: Q = Q::ONE;

fn b(x: u64) -> B {
    B::from_bits(x).unwrap()
}
fn q(x: u64, y: u64) -> Q {
    Q::new(b(x), b(y))
}

// Shift and reduce after every step using X^64 = X^4 + X^3 + X + 1.
fn binary_product(mut a: u64, mut c: u64) -> u64 {
    let mut result = 0;
    while c != 0 {
        if c & 1 == 1 {
            result ^= a;
        }
        a = (a << 1) ^ if a >> 63 == 0 { 0 } else { 0x1b };
        c >>= 1;
    }
    result
}

// Multiply out the four terms, replacing Y² by 1 + XY.
fn mul(x: Q, y: Q) -> Q {
    let (a, b) = x.into_components();
    let (c, d) = y.into_components();
    let (a, b, c, d) = (a.to_bits(), b.to_bits(), c.to_bits(), d.to_bits());
    let high = binary_product(b, d);
    q(
        binary_product(a, c) ^ high,
        binary_product(a, d) ^ binary_product(b, c) ^ binary_product(high, 2),
    )
}

struct Random(u64);
impl Random {
    fn word(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        self.word() as usize % n
    }
    fn scalar(&mut self) -> Q {
        q(self.word(), self.word())
    }
}

fn weights(prefix: &[Q]) -> Vec<Q> {
    (0..1 << prefix.len())
        .map(|i| {
            prefix.iter().enumerate().fold(O, |w, (k, &r)| {
                mul(w, if i & (1 << k) == 0 { O + r } else { r })
            })
        })
        .collect()
}

// Direct tensor-product evaluation in low-bit order, without folding.
fn open(tables: &[Table<'_>], weights: &[Q], suffix: usize) -> Vec<Q> {
    tables
        .iter()
        .map(|t| {
            weights.iter().enumerate().fold(Z, |v, (j, &w)| {
                let i = suffix * weights.len() + j;
                let x = match t {
                    Table::Bit(a) => {
                        if bool::from(a.evaluations()[i]) {
                            O
                        } else {
                            Z
                        }
                    }
                    Table::Base(a) => Q::new(a.evaluations()[i], B::ZERO),
                    Table::Extension(a) => a.evaluations()[i],
                };
                v + mul(w, x)
            })
        })
        .collect()
}

fn remaining(c: &Circuit<Q>, t: &[Table<'_>], n: usize, prefix: &[Q]) -> Q {
    let w = weights(prefix);
    let mut gates = Vec::with_capacity(c.output() + 1);
    let mut sum = Z;
    for suffix in 0..1 << (n - prefix.len()) {
        let values = open(t, &w, suffix);
        gates.clear();
        for &gate in &c.gates()[..=c.output()] {
            gates.push(match gate {
                Input(i) => values[i],
                Constant(v) => v,
                Add(i, j) => gates[i] + gates[j],
                Mul(i, j) => mul(gates[i], gates[j]),
            });
        }
        sum += gates[c.output()];
    }
    sum
}

struct Trace<'a> {
    circuit: &'a Circuit<Q>,
    point: &'a [Q],
    claims: Vec<Q>,
    messages: Vec<RoundPolynomial<Q>>,
    openings: Vec<Q>,
}

impl<'a> Trace<'a> {
    // Certify the full reference once by evaluating each polynomial at
    // d + 1 distinct extension points. All variants must then match exactly.
    fn certify(c: &'a Circuit<Q>, tables: &[Table<'_>], point: &'a [Q]) -> Self {
        let n = point.len();
        let claims: Vec<_> = (0..=n)
            .map(|k| remaining(c, tables, n, &point[..k]))
            .collect();
        let openings = open(tables, &weights(point), 0);
        assert_eq!(initial_claim(c, n, tables), Ok(claims[0]));
        assert_eq!(direct_claim(c, n, tables), Ok(claims[0]));
        let d = c.degree_bound();
        let mut p = Prover::reference(c, n, tables).unwrap();
        let mut messages = Vec::new();
        for (k, &r) in point.iter().enumerate() {
            let g = p.round_polynomial().unwrap();
            assert!(g.coefficients().len() <= d + 1);
            let mut prefix = point[..=k].to_vec();
            for j in 0..=d {
                let x = q(j as u64, 0xdead45);
                prefix[k] = x;
                let actual = g.coefficients().iter().rev().fold(Z, |v, &a| mul(v, x) + a);
                assert_eq!(actual, remaining(c, tables, n, &prefix));
            }
            messages.push(g);
            p.bind(r).unwrap();
        }
        assert_eq!(p.finish().unwrap(), openings);
        Self {
            circuit: c,
            point,
            claims,
            messages,
            openings,
        }
    }
}

// Exercise the same full and compressed verifier paths for every prover type.
macro_rules! check {
    ($trace:ident, $prover:expr) => {{
        let mut p = $prover;
        let t = &$trace;
        let mut full = Verifier::new(t.circuit, t.point.len(), t.claims[0]).unwrap();
        let mut compressed = Verifier::new(t.circuit, t.point.len(), t.claims[0]).unwrap();
        for (i, &r) in t.point.iter().enumerate() {
            let g = p.round_polynomial().unwrap();
            assert_eq!(g, t.messages[i]);
            let packet = CompressedRound::encode(&g, t.circuit.degree_bound()).unwrap();
            full.receive_round(g).unwrap();
            compressed.receive_compressed(packet).unwrap();
            p.bind(r).unwrap();
            full.bind(r).unwrap();
            compressed.bind(r).unwrap();
            assert_eq!(full.claim(), t.claims[i + 1]);
            assert_eq!(compressed.claim(), t.claims[i + 1]);
        }
        assert_eq!(p.finish().unwrap(), t.openings);
        let terminal = full.finish().unwrap();
        assert_eq!(terminal, compressed.finish().unwrap());
        assert_eq!(terminal.point, t.point);
        terminal.check(t.circuit, &t.openings).unwrap();
    }};
}

fn graph(r: &mut Random, idx: usize) -> Circuit<Q> {
    let mut gates = vec![
        Input(0),
        Input(1),
        Input(2),
        Input(3),
        Constant(r.scalar()),
        Constant(O),
        Constant(Z),
        Mul(0, 1),
        Mul(7, 2),
        Mul(3, 3),
        Mul(1, 3),
        Add(2, 2),
    ];
    let mut degrees = vec![1usize, 1, 1, 1, 0, 0, 0, 2, 3, 2, 2, 1];
    for _ in 0..25 {
        let i = r.below(gates.len());
        let j = if r.below(4) == 0 {
            i
        } else {
            r.below(gates.len())
        };
        let product = r.below(2) == 0 && degrees[i] + degrees[j] <= 16;
        gates.push(if product { Mul(i, j) } else { Add(i, j) });
        degrees.push(if product {
            degrees[i] + degrees[j]
        } else {
            degrees[i].max(degrees[j])
        });
    }
    let output = match idx % 13 {
        0 => 8,
        1 => 9,
        2 => 10,
        3 => 4,
        4 => 11,
        5 => 7,
        _ => 12 + r.below(25),
    };
    let c = Circuit::new(4, gates, output).unwrap();
    assert_eq!(c.degree_bound(), degrees[output]);
    c
}

#[test]
fn generated_transcripts() {
    use ProductKernel::*;
    let mut r = Random(0xa043_3f0b_65cd_f231);
    let (cases, exhaustive) = if cfg!(debug_assertions) {
        (20, 1)
    } else {
        (320, 24)
    };
    for _ in 0..10_000 {
        let a = r.scalar();
        let b = r.scalar();
        assert_eq!(a * b, mul(a, b));
    }
    for idx in 0..cases {
        let n = if idx < exhaustive {
            3 + idx % 2
        } else {
            idx % 6
        };
        let rows: Vec<_> = (0..1 << n)
            .map(|_| {
                (
                    F2::from(r.word() & 1 == 1),
                    b(r.word()),
                    r.scalar(),
                    b(r.word()),
                )
            })
            .collect();
        let a = Mle::from_evaluations(rows.iter().map(|x| x.0).collect()).unwrap();
        let b = Mle::from_evaluations(rows.iter().map(|x| x.1).collect()).unwrap();
        let d = Mle::from_evaluations(rows.iter().map(|x| x.2).collect()).unwrap();
        let e = Mle::from_evaluations(rows.iter().map(|x| x.3).collect()).unwrap();
        let t = [
            Table::Bit(&a),
            Table::Base(&b),
            Table::Extension(&d),
            Table::Base(&e),
        ];
        let c = graph(&mut r, idx);
        let point: Vec<_> = (0..n)
            .map(|_| match r.below(7) {
                0 => Z,
                1 => O,
                _ => r.scalar(),
            })
            .collect();
        let trace = Trace::certify(&c, &t, &point);
        let sum = trace.claims[0];
        let (actual, p) = Prover::prepare(&c, n, &t).unwrap();
        assert_eq!(sum, actual);
        check!(trace, p);
        check!(trace, Prover::with_claim(&c, n, &t, sum).unwrap());
        for iteration in 0..if idx < exhaustive { 384 } else { 10 } {
            let code = if idx < exhaustive {
                iteration
            } else {
                r.below(384)
            };
            let options = Options {
                product: [
                    Schoolbook,
                    QuadraticThree,
                    QuadraticClaim,
                    CubicClaim,
                    CubicAlpha,
                    Interpolate,
                ][code / 64],
                schedule: code & 1 != 0,
                prune: code & 2 != 0,
                squares: code & 4 != 0,
                native: code & 8 != 0,
                fuse: code & 16 != 0,
            };
            let hint = (code & 32 != 0).then_some(sum);
            let p = Prover::with_options(&c, n, &t, options, hint).unwrap();
            if idx >= exhaustive && iteration == 0 && n >= 2 {
                let _workers = 2 + r.below(3);
                #[cfg(feature = "parallel")]
                let p = p.with_worker_cutoff(_workers, 1).unwrap();
                check!(trace, p);
            } else {
                check!(trace, p);
            }
        }
        // Cover scaled and shifted products without perturbing the RNG sequence.
        if idx % 13 < 3 {
            let mut gates = c.gates().to_vec();
            let j = gates.len();
            gates.extend([Add(c.output(), 4), Mul(4, j), Add(j + 1, 5)]);
            let affine = Circuit::new(4, gates, j + 2).unwrap();
            let wrapped = Trace::certify(&affine, &t, &point);
            for mode in [Direct::Scalar, Direct::Deferred, Direct::Simd] {
                for hint in [None, Some(wrapped.claims[0])] {
                    let p = Prover::direct(&affine, n, &t, hint, mode).unwrap();
                    check!(wrapped, p);
                }
            }
        }
    }
}

#[test]
fn specialized_provers_share_the_tensor_oracle() {
    let mut r = Random(0x543a_404a_bfe2_1234);
    let point = [r.scalar(), r.scalar(), r.scalar(), r.scalar(), Z, O];
    for n in 0..=point.len() {
        let point = &point[..n];
        let rows = 0..1 << n;
        let a = Mle::from_evaluations(rows.clone().map(|_| F2::from(r.word() & 1 == 1)).collect())
            .unwrap();
        let bcols: [_; 3] = core::array::from_fn(|_| {
            Mle::from_evaluations(rows.clone().map(|_| b(r.word())).collect()).unwrap()
        });
        let b = &bcols[0];
        let x = Mle::from_evaluations(rows.clone().map(|_| r.scalar()).collect()).unwrap();
        let y = Mle::from_evaluations(rows.map(|_| r.scalar()).collect()).unwrap();
        let mixed = [Table::Bit(&a), Table::Base(b), Table::Extension(&x)];
        let cubic = Circuit::from_products(3, &[(O, &[0, 1, 2])]).unwrap();
        let trace = Trace::certify(&cubic, &mixed, point);
        let packed = PackedBits::pack(&a);
        let streams = [
            Source::Packed(&packed),
            Source::Dense(mixed[1]),
            Source::Dense(mixed[2]),
        ];
        for delay in 0..=n {
            check!(
                trace,
                StreamingProver::new(&cubic, n, &streams, delay).unwrap()
            );
        }
        for delay in [MaskDelay::Three, MaskDelay::Four] {
            let (s, p) = MaskedProver::prepare(&a, b, &x, delay).unwrap();
            assert_eq!(s, trace.claims[0]);
            check!(trace, p);
            #[cfg(feature = "parallel")]
            {
                let (s, p) = MaskedProver::prepare_parallel(&a, b, &x, delay, 3, 1).unwrap();
                assert_eq!(s, trace.claims[0]);
                check!(trace, p);
            }
        }
        let z: Vec<_> = (0..n).map(|_| r.scalar()).collect();
        let eq = Mle::from_evaluations(weights(&z)).unwrap();
        let equality = [
            Table::Extension(&x),
            Table::Extension(&y),
            Table::Extension(&eq),
        ];
        let trace = Trace::certify(&cubic, &equality, point);
        for mode in [EqualityMode::Split, EqualityMode::Stream] {
            let (s, p) = EqualityProver::prepare(&x, &y, &z, mode).unwrap();
            assert_eq!(s, trace.claims[0]);
            check!(trace, p);
        }

        let bases = bcols.each_ref().map(Table::Base);
        let forms = Circuit::new(
            3,
            vec![
                Input(0),
                Input(1),
                Input(2),
                Add(0, 1),
                Add(1, 2),
                Mul(3, 4),
                Mul(5, 1),
            ],
            6,
        )
        .unwrap();
        let trace = Trace::certify(&forms, &bases, point);
        for mode in [FormMode::Materialize, FormMode::Recompute] {
            let (s, p) =
                FormProver::prepare(&forms, &bcols, [&[0, 1], &[1, 2], &[1]], mode).unwrap();
            assert_eq!(s, trace.claims[0]);
            check!(trace, p);
        }
        let graph = Circuit::new(
            3,
            vec![Input(0), Input(1), Mul(0, 1), Mul(1, 0), Mul(1, 1)],
            4,
        )
        .unwrap();
        let mut claims = Vec::new();
        for id in [2, 3, 2, 4, 4] {
            let expr = Circuit::new(3, graph.gates().to_vec(), id).unwrap();
            claims.push((id, remaining(&expr, &bases, n, &[])));
        }
        let batch = Batch::new(&graph, n, &claims).unwrap();
        let u = r.scalar();
        for factors in [[u, u, Z, O, O], [u, u, O, u, Z], [O, u, u, O, Z]] {
            let dots = batch.combine_products(&factors).unwrap();
            let trace = Trace::certify(dots.statement().circuit(), &bases, point);
            assert_eq!(trace.claims[0], dots.statement().claim());
            check!(trace, dots.prover(&bases).unwrap());
        }
    }
}

#[test]
fn degree_limit_by_repeated_frobenius() {
    // On the single input X, X^1024 has just the leading coefficient.
    let mut gates = vec![Input(0)];
    gates.extend((0..10).map(|i| Mul(i, i)));
    let c = Circuit::new(1, gates, 10).unwrap();
    let x = Mle::from_evaluations(vec![Z, O]).unwrap();
    let tables = [Table::Extension(&x)];
    let r = q(0x9425, 0x9781);
    let at_r = (0..10).fold(r, |v, _| mul(v, v));
    let mut coeffs = vec![Z; 1025];
    coeffs[1024] = O;
    let trace = Trace {
        circuit: &c,
        point: &[r],
        claims: vec![O, at_r],
        messages: vec![RoundPolynomial::from_coefficients(coeffs)],
        openings: vec![r],
    };
    check!(trace, Prover::new(&c, 1, &tables).unwrap());
    check!(trace, Prover::with_claim(&c, 1, &tables, O).unwrap());
}

#[path = "../benches/circuits/graph.rs"]
mod graph;

fn check_circuit_masks(c: &Circuit<Q>, point: &[Q], r: &mut Random) {
    use kyet_sumcheck::{CircuitOptions, CircuitPlan};

    // Keep the benchmark's interleaved field order. Every original input,
    // including a dead or materialized one, is checked at the final point.
    let rows = 0..1 << point.len();
    let columns: Vec<_> = (0..c.input_count().div_ceil(3))
        .map(|_| {
            let base = Mle::from_evaluations(rows.clone().map(|_| b(r.word())).collect()).unwrap();
            let ext = Mle::from_evaluations(rows.clone().map(|_| r.scalar()).collect()).unwrap();
            let bits =
                Mle::from_evaluations(rows.clone().map(|_| F2::from(r.word() & 1 == 1)).collect())
                    .unwrap();
            (base, ext, bits)
        })
        .collect();
    let tables: Vec<_> = columns
        .iter()
        .flat_map(|(base, ext, bits)| [Table::Base(base), Table::Extension(ext), Table::Bit(bits)])
        .take(c.input_count())
        .collect();
    let trace = Trace::certify(c, &tables, point);
    for mask in 0..=u8::MAX {
        let options = CircuitOptions {
            cse: mask & 1 != 0,
            commute: mask & 2 != 0,
            factor: mask & 4 != 0,
            simplify: mask & 8 != 0,
            cost: mask & 16 != 0,
            // Bit 7 inverts the formerly shared filter for affine columns.
            materialize_cost: (mask & 16 != 0) ^ (mask & 128 != 0),
            demand: mask & 32 != 0,
            materialize: mask & 64 != 0,
        };
        let plan = CircuitPlan::new(c, point.len(), options).unwrap();
        let (sum, p) = plan.prepare(&tables).unwrap();
        assert_eq!(
            sum,
            trace.claims[0],
            "mask {mask:08b}, graph {:?}",
            graph::stats(c)
        );
        // Use the original degree bound for both verifiers even if the plan
        // simplifies the expression to a lower-degree or constant circuit.
        check!(trace, p);
    }
}

#[test]
fn circuit_plans_on_generated_graphs() {
    let mut r = Random(0x5192_d30a_9f8c_b716);
    for idx in 0..320 {
        let c = graph(&mut r, idx);
        let point: Vec<_> = (0..idx % 6)
            .map(|_| match r.below(7) {
                0 => Z,
                1 => O,
                _ => r.scalar(),
            })
            .collect();
        check_circuit_masks(&c, &point, &mut r);
    }
}

#[test]
fn circuit_plans_on_benchmark_families() {
    let mut r = Random(0x5838_e1f4_9140_d763);
    for name in graph::NAMES {
        let c = graph::circuit(name, 8);
        let point = [r.scalar(), r.scalar()];
        check_circuit_masks(&c, &point, &mut r);
    }
}

#[test]
fn circuit_plans_on_full_benchmark_graphs() {
    // Use the benchmark's actual gates and fanout, but only two variables.
    // The independent tensor oracle then needs just four vertices per graph.
    let mut random = Random(0x3714_dc06_b441_72d5);
    for w in [32, 128] {
        for name in graph::NAMES {
            let c = graph::circuit(name, w);
            let point = [random.scalar(), random.scalar()];
            check_circuit_masks(&c, &point, &mut random);
        }
    }
}

#[test]
fn circuit_plans_on_shared_and_reversed_nonlinear_factors() {
    // S = AB+CD. The first two terms reuse S. The third rebuilds DC+BA.
    // Extracting S from SE + FS + (DC+BA)G must preserve every round.
    let c = Circuit::new(
        7,
        vec![
            Input(0),
            Input(1),
            Input(2),
            Input(3),
            Input(4),
            Input(5),
            Input(6),
            Mul(0, 1),
            Mul(2, 3),
            Add(7, 8),
            Mul(9, 4),
            Mul(5, 9),
            Mul(3, 2),
            Mul(1, 0),
            Add(12, 13),
            Mul(14, 6),
            Add(10, 11),
            Add(16, 15),
        ],
        17,
    )
    .unwrap();
    let mut random = Random(0xa6c8_d853_6be5_f4b3);
    check_circuit_masks(&c, &[q(0, 1), q(5, 7), q(13, 2)], &mut random);
}

#[test]
fn materializing_affine_columns_preserves_off_cube_products_and_input_order() {
    use kyet_sumcheck::{CircuitOptions, CircuitPlan};

    // X is the low bit, Y is the next bit. A = (k+X)+k and B = 1+X.
    // Every vertex product AB vanishes, but H = ABY has g₀ = X + X².
    // A cut at A leaves original sources 1 and 4 and a new affine column.
    // Return all six original openings, including unused positions 0 and 3.
    let k = q(7, 0);
    let unused = q(37, 13);
    let u = Mle::from_evaluations(vec![unused; 4]).unwrap();
    let y = Mle::from_evaluations(vec![b(0), b(0), b(1), b(1)]).unwrap();
    let offset = Mle::from_evaluations(vec![b(7); 4]).unwrap();
    let xy_sum = Mle::from_evaluations(vec![Z, O, O, Z]).unwrap();
    let complement =
        Mle::from_evaluations([true, false, true, false].map(F2::from).to_vec()).unwrap();
    let shifted = Mle::from_evaluations(vec![k, k + O, k, k + O]).unwrap();
    let tables = [
        Table::Extension(&u),
        Table::Base(&y),
        Table::Base(&offset),
        Table::Extension(&xy_sum),
        Table::Bit(&complement),
        Table::Extension(&shifted),
    ];
    let c = Circuit::new(
        6,
        vec![
            Input(5),
            Input(2),
            Add(0, 1),
            Input(4),
            Mul(2, 3),
            Input(1),
            Mul(4, 5),
            Input(0),
            Input(3),
            Mul(7, 8),
        ],
        6,
    )
    .unwrap();
    let point = [q(0, 1), q(9, 17)];
    let [r, s] = point;
    let ab = mul(r, O + r);
    assert_ne!(ab, Z);
    let trace = Trace::certify(&c, &tables, &point);
    assert_eq!(trace.messages[0].coefficients(), &[Z, O, O]);
    assert_eq!(trace.messages[1].coefficients(), &[Z, ab]);
    assert_eq!(trace.claims, [Z, ab, mul(ab, s)]);
    assert_eq!(trace.openings, [unused, s, k, r + s, O + r, k + r]);
    for mask in 0..=u8::MAX {
        let options = CircuitOptions {
            cse: mask & 1 != 0,
            commute: mask & 2 != 0,
            factor: mask & 4 != 0,
            simplify: mask & 8 != 0,
            cost: mask & 16 != 0,
            // Bit 7 inverts the formerly shared filter for affine columns.
            materialize_cost: (mask & 16 != 0) ^ (mask & 128 != 0),
            demand: mask & 32 != 0,
            materialize: mask & 64 != 0,
        };
        let plan = CircuitPlan::new(&c, point.len(), options).unwrap();
        assert_eq!(
            plan.materialized_columns(),
            usize::from(options.materialize && !options.materialize_cost),
            "mask {mask:08b}"
        );
        let (sum, p) = plan.prepare(&tables).unwrap();
        assert_eq!(sum, Z, "mask {mask:08b}");
        check!(trace, p);
    }
}

#[test]
fn reused_plan_rebuilds_affine_columns_and_running_claims() {
    use kyet_sumcheck::{CircuitOptions, CircuitPlan};

    // (A+B)C cuts A+B and keeps C. Finish must recover A, B and the unused input.
    let c = Circuit::new(
        4,
        vec![Input(0), Input(1), Add(0, 1), Input(2), Mul(2, 3)],
        4,
    )
    .unwrap();
    let options = CircuitOptions {
        materialize: true,
        demand: true,
        ..Default::default()
    };
    let plan = CircuitPlan::new(&c, 3, options).unwrap();
    assert_eq!(plan.materialized_columns(), 1);
    assert_eq!((plan.round_work(false).0, plan.round_work(true).0), (4, 2));

    // A = aX, B = hXY. Switch C from Z to YZ so the second round
    // changes from a line to a quadratic with a nonzero linear term.
    for (a, h, yz, point) in [
        (b(2), q(0, 1), false, [q(4, 1), q(11, 7), q(9, 3)]),
        (b(3), q(5, 7), true, [q(8, 3), q(1, 2), q(5, 4)]),
    ] {
        let base = Mle::from_evaluations([B::ZERO, a].repeat(4)).unwrap();
        let wide = Mle::from_evaluations([Z, Z, Z, h].repeat(2)).unwrap();
        let mask = if yz { 6 } else { 4 };
        let bits =
            Mle::from_evaluations((0..8).map(|i| F2::from(i & mask == mask)).collect()).unwrap();
        let unused = Mle::from_evaluations(
            (0usize..8)
                .map(|i| F2::from(i.count_ones() % 2 == 1))
                .collect(),
        )
        .unwrap();
        let tables = [
            Table::Base(&base),
            Table::Extension(&wide),
            Table::Bit(&bits),
            Table::Bit(&unused),
        ];
        let trace = Trace::certify(&c, &tables, &point);
        let [r, s, t] = point;
        let ar = mul(Q::new(a, B::ZERO), r);
        let hr = mul(h, r);
        assert_eq!(
            trace.openings,
            [ar, mul(hr, s), if yz { mul(s, t) } else { t }, r + s + t]
        );
        let expected = if yz { vec![Z, ar, hr] } else { vec![ar, hr] };
        assert_eq!(trace.messages[1].coefficients(), expected);

        let (sum, p) = plan.prepare(&tables).unwrap();
        assert_eq!(sum, if yz { Q::new(a, B::ZERO) + h } else { h });
        assert_eq!(sum, trace.claims[0]);
        check!(trace, p);
    }
}

#[test]
fn copied_subtrees_cost_as_little_as_explicit_sharing() {
    use kyet_sumcheck::{CircuitOptions, CircuitPlan};

    for (width, n) in [(32, 9), (128, 7)] {
        let shared = graph::circuit("shared", width);
        let explicit = CircuitPlan::new(&shared, n, CircuitOptions::default()).unwrap();
        let options = CircuitOptions {
            cse: true,
            commute: true,
            ..Default::default()
        };
        for name in ["copies", "reversed"] {
            let graph = graph::circuit(name, width);
            let original = CircuitPlan::new(&graph, n, CircuitOptions::default()).unwrap();
            let merged = CircuitPlan::new(&graph, n, options).unwrap();
            for later in [false, true] {
                assert_eq!(merged.round_work(later), explicit.round_work(later));
                assert!(merged.round_work(later).0 < original.round_work(later).0);
            }
        }
    }
}
