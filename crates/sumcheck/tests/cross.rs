//! Seeded cross-checks of the same public statement under several execution paths.

mod oracle;

use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly, equality_hypercube};
use kyet_sumcheck::{
    Batch, Circuit, CompressedRound, Delivery, Direct, EqualityMode, EqualityProver, Error,
    FormMode, FormProver, Gate::*, Options, PackedBits, ProductKernel, Prover, RoundPolynomial,
    SelectorGroup, SelectorWeights, Source, StreamingProver, Table, Verifier, run_interactive,
};
use oracle::{base, indexed, q, remaining, values};

const Z: Q = Q::ZERO;
const O: Q = Q::ONE;

struct Seed(u64);

impl Seed {
    fn word(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        self.0
    }

    fn scalar(&mut self) -> Q {
        q(self.word(), self.word())
    }

    fn point(&mut self, n: usize) -> Vec<Q> {
        (0..n)
            .map(|i| match i % 4 {
                1 => Z,
                2 => O,
                _ => self.scalar(),
            })
            .collect()
    }
}

struct Expected<'a> {
    circuit: &'a Circuit<Q>,
    point: &'a [Q],
    sum: Q,
    openings: Vec<Q>,
    messages: Vec<RoundPolynomial<Q>>,
}

impl<'a> Expected<'a> {
    // Identify each polynomial independently at d+1 distinct field points.
    fn new(
        circuit: &'a Circuit<Q>,
        tables: &[Table<'_>],
        point: &'a [Q],
        expression: impl Fn(&[Q]) -> Q,
    ) -> Self {
        let n = point.len();
        let sum = remaining(tables, n, &[], &expression);
        let openings = values(tables, point);
        let mut p = Prover::reference(circuit, n, tables).unwrap();
        let mut messages = Vec::new();
        for (i, &r) in point.iter().enumerate() {
            let g = p.round_polynomial().unwrap();
            let d = circuit.degree_bound();
            assert!(g.degree().is_none_or(|degree| degree <= d));
            for j in 0..=d {
                let x = q(j as u64, 0);
                let mut prefix = point[..i].to_vec();
                prefix.push(x);
                assert_eq!(g.evaluate(x), remaining(tables, n, &prefix, &expression));
            }
            messages.push(g);
            p.bind(r).unwrap();
        }
        assert_eq!(p.finish().unwrap(), openings);
        Self {
            circuit,
            point,
            sum,
            openings,
            messages,
        }
    }
}

// Exercise each concrete prover directly without requiring a shared execution trait.
macro_rules! compare {
    ($expected:expr, $prover:expr) => {{
        let t = &$expected;
        let mut prover = $prover;
        let bound = t.circuit.degree_bound();
        let mut full = Verifier::new(t.circuit, t.point.len(), t.sum).unwrap();
        let mut compact = Verifier::new(t.circuit, t.point.len(), t.sum).unwrap();
        for (expected, &r) in t.messages.iter().zip(t.point) {
            assert_eq!(prover.bind(r + O), Err(Error::MissingRound));
            let g = prover.round_polynomial().unwrap();
            assert_eq!(&g, expected);
            assert_eq!(prover.round_polynomial(), Err(Error::PendingRound));
            let message = CompressedRound::encode(&g, bound).unwrap();
            // Rejection of an unrelated packet cannot advance either party.
            let empty = CompressedRound::from_elements(vec![]);
            assert_eq!(compact.receive_compressed(empty), Err(Error::Width));
            assert_eq!(compact.bind(r + O), Err(Error::MissingRound));
            compact.receive_compressed(message).unwrap();
            full.receive_round(g).unwrap();
            assert_eq!(
                full.receive_round(RoundPolynomial::zero()),
                Err(Error::PendingRound)
            );
            full.bind(r).unwrap();
            compact.bind(r).unwrap();
            prover.bind(r).unwrap();
            assert_eq!(full.claim(), compact.claim());
        }
        assert_eq!(prover.round_polynomial(), Err(Error::Finished));
        assert_eq!(prover.finish().unwrap(), t.openings);
        let terminal = full.finish().unwrap();
        assert_eq!(terminal, compact.finish().unwrap());
        assert_eq!(terminal.point, t.point);
        terminal.check(t.circuit, &t.openings).unwrap();
    }};
}

#[test]
fn generated_products_and_cancellations_across_execution_paths() {
    let mut rng = Seed(0xbf90_0f6c_e0ad_31ca);
    for case in 0..24 {
        let n = [0, 1, 3, 5][case % 4];
        let count = 1 << n;
        let point = rng.point(n);
        let bits = Mle::from_evaluations(
            (0..count)
                .map(|_| F2::from(rng.word() >> 63 != 0))
                .collect(),
        )
        .unwrap();
        let base_col =
            Mle::from_evaluations((0..count).map(|_| base(rng.word())).collect()).unwrap();
        let wide = Mle::from_evaluations((0..count).map(|_| rng.scalar()).collect()).unwrap();
        let packed = PackedBits::pack(&bits);
        let tables = [
            Table::Bit(&bits),
            Table::Base(&base_col),
            Table::Extension(&wide),
        ];
        let sources = [
            Source::Packed(&packed),
            Source::Dense(tables[1]),
            Source::Dense(tables[2]),
        ];
        let factors: Vec<Vec<usize>> = (0..4)
            .map(|j| {
                let degree = 1 + (case + j) % 6;
                (0..degree)
                    .map(|_| (rng.word() >> 32) as usize % 3)
                    .collect()
            })
            .collect();
        let terms: Vec<(Q, &[usize])> = match case / 4 {
            0 => vec![(O, &[2, 0, 1])],
            1 => vec![(O, &[1, 2])],
            2 => vec![(O, &factors[0]), (O, &factors[0])],
            3 => vec![(rng.scalar(), &[])],
            _ => factors
                .iter()
                .map(|ids| (rng.scalar(), ids.as_slice()))
                .collect(),
        };
        let c = Circuit::from_products(3, &terms).unwrap();
        let expected = Expected::new(&c, &tables, &point, |v| indexed(&terms, v));
        let (sum, p) = Prover::prepare(&c, n, &tables).unwrap();
        assert_eq!(sum, expected.sum);
        compare!(expected, p);
        let (sum, p) = Prover::prepare_direct(&c, n, &tables, Direct::Simd).unwrap();
        assert_eq!(sum, expected.sum);
        #[cfg(feature = "parallel")]
        let p = p.with_worker_cutoff(3, 1).unwrap();
        compare!(expected, p);
        let opts = Options {
            native: case % 3 == 0,
            fuse: case % 2 == 1,
            squares: true,
            prune: true,
            product: ProductKernel::Interpolate,
            ..Default::default()
        };
        compare!(
            expected,
            Prover::with_options(&c, n, &tables, opts, Some(sum)).unwrap()
        );
        for delay in [0, n / 2, n] {
            compare!(
                expected,
                StreamingProver::new(&c, n, &sources, delay).unwrap()
            );
        }
        for format in [Delivery::Full, Delivery::Compressed] {
            let checked = run_interactive(
                &c,
                n,
                &tables,
                sum,
                format,
                |i, delivered| {
                    let g = &expected.messages[i];
                    match format {
                        Delivery::Full => assert_eq!(delivered, g.coefficients()),
                        Delivery::Compressed => assert_eq!(
                            delivered,
                            CompressedRound::encode(g, c.degree_bound())
                                .unwrap()
                                .elements()
                        ),
                    }
                    Ok::<_, Error>(point[i])
                },
                |r| Ok(values(&tables, r)),
            )
            .unwrap();
            assert_eq!(checked, point);
        }
    }
}

#[test]
fn structured_equality_and_collapsed_selectors_match_dense_cubics() {
    let mut rng = Seed(0x4017_f5c6_48df_383b);
    let c = Circuit::from_products(3, &[(O, &[0, 1, 2])]).unwrap();
    for n in [0, 1, 3, 5] {
        let count = 1 << n;
        let point = rng.point(n);
        let mut z = rng.point(n);
        if n == 3 {
            z[0] = O + point[0];
        }
        let eq = Mle::from_evaluations(equality_hypercube(&z).unwrap()).unwrap();
        let bits: Vec<_> = (0..8)
            .map(|_| {
                Mle::from_evaluations(
                    (0..count)
                        .map(|_| F2::from(rng.word() >> 63 != 0))
                        .collect(),
                )
                .unwrap()
            })
            .collect();
        let selectors = SelectorGroup::new(&bits.iter().collect::<Vec<_>>()).unwrap();
        let original: Vec<_> = bits.iter().map(Table::Bit).collect();
        let independent = values(&original, &point);
        for method in [
            SelectorWeights::Dense,
            SelectorWeights::Split,
            SelectorWeights::Stream,
        ] {
            assert_eq!(selectors.openings(&point, method).unwrap(), independent);
        }
        let sum = Mle::from_evaluations(
            selectors
                .sum()
                .evaluations()
                .iter()
                .map(|&bit| if bool::from(bit) { O } else { Z })
                .collect(),
        )
        .unwrap();
        let wide = Mle::from_evaluations((0..count).map(|_| rng.scalar()).collect()).unwrap();
        let tables = [
            Table::Bit(selectors.sum()),
            Table::Extension(&wide),
            Table::Extension(&eq),
        ];
        let expected = Expected::new(&c, &tables, &point, |v| v[0] * v[1] * v[2]);
        assert_eq!(
            expected.openings[0],
            independent.iter().fold(Z, |s, &x| s + x)
        );
        compare!(
            expected,
            Prover::direct(&c, n, &tables, None, Direct::Deferred).unwrap()
        );
        for mode in [EqualityMode::Stream, EqualityMode::Split] {
            let p = EqualityProver::new(&sum, &wide, &z, mode).unwrap();
            assert_eq!(p.sum(), expected.sum);
            compare!(expected, p);
        }
    }
}

#[test]
fn overlapping_forms_and_weighted_products_keep_all_openings() {
    let mut rng = Seed(0x0fa1_d758_35c9_2215);
    for n in [0, 1, 3, 5] {
        let point = rng.point(n);
        let columns: Vec<_> = (0..4)
            .map(|_| {
                Mle::from_evaluations((0..1 << n).map(|_| base(rng.word())).collect()).unwrap()
            })
            .collect();
        let tables: Vec<_> = columns.iter().map(Table::Base).collect();
        // (A+B)² C and (A+B)(AC+BC) agree as formal polynomials.
        let c = Circuit::new(
            4,
            vec![
                Input(0),
                Input(1),
                Input(2),
                Mul(0, 2),
                Mul(1, 2),
                Add(0, 1),
                Add(3, 4),
                Mul(5, 6),
            ],
            7,
        )
        .unwrap();
        let forms: [&[usize]; 3] = [&[0, 1], &[0, 1], &[2]];
        let expected = Expected::new(&c, &tables, &point, |v| (v[0] + v[1]).square() * v[2]);
        for mode in [FormMode::Materialize, FormMode::Recompute] {
            compare!(
                expected,
                FormProver::new(&c, &columns, forms, mode, None).unwrap()
            );
        }
        let claims = [
            (3, remaining(&tables, n, &[], &|v| v[0] * v[2])),
            (4, remaining(&tables, n, &[], &|v| v[1] * v[2])),
        ];
        let weights = [rng.scalar(), rng.scalar()];
        let batch = Batch::new(&c, n, &claims).unwrap();
        let direct = batch.combine_products(&weights).unwrap();
        let general = batch.combine(&weights).unwrap();
        let factored = batch.combine_factored(&weights).unwrap();
        let weighted = Expected::new(general.circuit(), &tables, &point, |v| {
            (weights[0] * v[0] + weights[1] * v[1]) * v[2]
        });
        assert_eq!(weighted.sum, direct.statement().claim());
        compare!(weighted, general.prover(&tables).unwrap());
        compare!(weighted, factored.prover(&tables).unwrap());
        compare!(weighted, direct.prover(&tables).unwrap());
    }
}

#[test]
fn guard_extreme_dimensions_and_normalized_widths_before_allocation() {
    let mut gates = vec![Input(0)];
    gates.extend((0..10).map(|i| Mul(i, i)));
    gates.push(Add(10, 10));
    let c = Circuit::new(1, gates, 11).unwrap();
    let x = Mle::from_evaluations(vec![F2::ZERO, F2::ONE]).unwrap();
    let packed = PackedBits::pack(&x);
    let tables = [Table::Bit(&x)];
    let sources = [Source::Packed(&packed)];
    assert!(matches!(
        Prover::prepare_direct(&c, usize::MAX, &tables, Direct::Scalar),
        Err(Error::ResourceLimit)
    ));
    assert!(matches!(
        StreamingProver::new(&c, 1, &sources, usize::MAX),
        Err(Error::Dimension)
    ));
    assert!(matches!(
        SelectorGroup::new(&[&x; 9]),
        Err(Error::InputCount)
    ));
    let oversized = vec![(0, Z); 65_537];
    assert!(matches!(
        Batch::new(&c, 1, &oversized),
        Err(Error::ResourceLimit)
    ));
    let (sum, p) = Prover::prepare_direct(&c, 1, &tables, Direct::Simd).unwrap();
    assert_eq!(sum, Z);
    assert_eq!(c.degree_bound(), 1024);
    let point = [q(2, 1 << 63)];
    let expected = Expected {
        circuit: &c,
        point: &point,
        sum,
        openings: point.to_vec(),
        messages: vec![RoundPolynomial::zero()],
    };
    compare!(expected, p);
    let g = CompressedRound::encode(&RoundPolynomial::<Q>::zero(), 1024).unwrap();
    assert_eq!(g.elements(), vec![Z; 1024]);
    assert_eq!(g.decode(usize::MAX, Z), Err(Error::ResourceLimit));
}
