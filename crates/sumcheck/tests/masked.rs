//! Delayed selector binding against the original vertices and dense convolution.

mod oracle;

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{
    Circuit, CompressedRound, Error, MaskDelay, MaskedProver, Prover, SelectorGroup,
    SelectorWeights, Table, Verifier,
};
use oracle::{base, indexed, q, remaining, values};

const DELAYS: [MaskDelay; 2] = [MaskDelay::Three, MaskDelay::Four];
const Z: Q = Q::ZERO;
const O: Q = Q::ONE;

fn word(i: usize) -> u64 {
    (i as u64 + 11).wrapping_mul(0xda94_2042_e4dd_58b5)
}

fn columns(n: usize, bit: impl Fn(usize) -> bool) -> (Mle<F2>, Mle<B>, Mle<Q>) {
    let rows = 0usize..1 << n;
    let a = Mle::from_evaluations(rows.clone().map(|i| F2::from(bit(i))).collect()).unwrap();
    let b = Mle::from_evaluations(rows.clone().map(|i| base(word(i))).collect()).unwrap();
    let c =
        Mle::from_evaluations(rows.map(|i| q(word(3 * i + 1), word(i * i + 2))).collect()).unwrap();
    (a, b, c)
}

fn compare(a: &Mle<F2>, b: &Mle<B>, c: &Mle<Q>, point: &[Q]) {
    let n = point.len();
    let t = [Table::Bit(a), Table::Base(b), Table::Extension(c)];
    let terms = [(O, &[0, 1, 2][..])];
    let circuit = Circuit::from_products(3, &terms).unwrap();
    let eval = |prefix: &[Q]| remaining(&t, n, prefix, &|v| indexed(&terms, v));
    let sum = a.evaluations().iter().enumerate().fold(Z, |s, (i, &bit)| {
        if bool::from(bit) {
            s + Q::new(b.evaluations()[i], B::ZERO) * c.evaluations()[i]
        } else {
            s
        }
    });
    let independent = values(&t, point);
    let mut reference = Prover::reference(&circuit, n, &t).unwrap();
    let mut full = Verifier::new(&circuit, n, sum).unwrap();
    let mut compact = Verifier::new(&circuit, n, sum).unwrap();
    let mut provers = Vec::new();
    for delay in DELAYS {
        let (actual, p) = MaskedProver::prepare(a, b, c, delay).unwrap();
        assert_eq!(actual, sum);
        provers.push(p);
        #[cfg(feature = "parallel")]
        {
            let (actual, p) = MaskedProver::prepare_parallel(a, b, c, delay, 3, 1).unwrap();
            assert_eq!(actual, sum);
            provers.push(p);
        }
    }
    for (i, &r) in point.iter().enumerate() {
        let expected = reference.round_polynomial().unwrap();
        assert!(expected.degree().is_none_or(|d| d <= 3));
        if n <= 5 {
            // Four distinct samples identify this cubic even if high coefficients vanish.
            for x in [Z, O, q(0, 1), q(1, 1)] {
                let mut prefix = point[..i].to_vec();
                prefix.push(x);
                assert_eq!(expected.evaluate(x), eval(&prefix));
            }
        }
        for p in &mut provers {
            assert_eq!(p.bind(r + O), Err(Error::MissingRound));
            assert_eq!(p.round_polynomial().unwrap(), expected, "n={n}, round={i}");
            assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
        }
        compact
            .receive_compressed(CompressedRound::encode(&expected, 3).unwrap())
            .unwrap();
        full.receive_round(expected).unwrap();
        full.bind(r).unwrap();
        compact.bind(r).unwrap();
        assert_eq!(compact.claim(), full.claim());
        if n <= 5 {
            assert_eq!(full.claim(), eval(&point[..=i]));
        }
        reference.bind(r).unwrap();
        for p in &mut provers {
            p.bind(r).unwrap();
        }
    }
    for mut p in provers {
        assert_eq!(p.round_polynomial(), Err(Error::Finished));
        assert_eq!(p.bind(O), Err(Error::Finished));
        assert_eq!(p.finish().unwrap(), independent);
    }
    assert_eq!(reference.finish().unwrap(), independent);
    let terminal = full.finish().unwrap();
    assert_eq!(compact.finish().unwrap(), terminal);
    assert_eq!(terminal.point, point);
    terminal.check(&circuit, &independent).unwrap();
}

#[test]
fn short_tables_and_first_dense_round_match_the_original_cube() {
    let point = [q(2, 1 << 63), q(0, 1), q(3, 5), q(7, 9), O, Z];
    for n in 0..=point.len() {
        let (a, b, c) = columns(n, |i| i % 5 < 3);
        compare(&a, &b, &c, &point[..n]);
    }
    // Both endpoints of each selector pair agree and all selector slopes are zero.
    let (a, b, c) = columns(5, |_| true);
    compare(&a, &b, &c, &[Z, O, Z, O, q(19, 3)]);
}

#[test]
fn every_byte_mask_occurs_on_each_side_and_as_a_slope() {
    // At round four, group j contributes byte pairs [j,0] and [0,j].
    let (a, b, c) = columns(13, |i| {
        let byte = if matches!((i / 8) % 4, 0 | 3) {
            i / 32
        } else {
            0
        };
        byte & (1 << (i % 8)) != 0
    });
    let point: Vec<_> = (0..13).map(|i| q(word(i + 20), word(2 * i + 1))).collect();
    compare(&a, &b, &c, &point);
}

#[test]
fn cancelled_selectors_still_return_every_original_opening() {
    let n = 6;
    let r = [q(2, 3), q(0, 1), q(1, 7), O, Z, q(3, 2)];
    let (a, b, c) = columns(n, |i| i & 1 != 0);
    let group = SelectorGroup::new(&[&a, &a]).unwrap();
    let original = [
        Table::Bit(&a),
        Table::Bit(&a),
        Table::Base(&b),
        Table::Extension(&c),
    ];
    let circuit = Circuit::from_products(4, &[(O, &[0, 2, 3]), (O, &[1, 2, 3])]).unwrap();
    let independent = values(&original, &r);
    assert_eq!(independent[0], r[0]);
    assert!(!independent[2].is_zero() && !independent[3].is_zero());
    for delay in DELAYS {
        let (sum, mut p) = MaskedProver::prepare(group.sum(), &b, &c, delay).unwrap();
        assert_eq!(sum, Z);
        let mut v = Verifier::new(&circuit, n, sum).unwrap();
        for x in r {
            let g = p.round_polynomial().unwrap();
            assert!(g.coefficients().is_empty());
            v.receive_round(g).unwrap();
            v.bind(x).unwrap();
            p.bind(x).unwrap();
        }
        let terminal = v.finish().unwrap();
        let three = p.finish().unwrap();
        assert_eq!(three[0], Z);
        let mut opened = group
            .openings(&terminal.point, SelectorWeights::Blocks)
            .unwrap();
        opened.extend_from_slice(&three[1..]);
        assert_eq!(opened, independent);
        terminal.check(&circuit, &independent).unwrap();
    }
}

#[test]
fn reject_mismatches_and_incomplete_proofs() {
    let (a, b, c) = columns(6, |i| i % 3 == 0);
    let (x, y, z) = columns(5, |_| true);
    for delay in DELAYS {
        for (s, w, e) in [(&x, &b, &c), (&a, &y, &c), (&a, &b, &z)] {
            assert!(matches!(
                MaskedProver::prepare(s, w, e, delay),
                Err(Error::Dimension)
            ));
        }
        for rounds in 0..6 {
            let (_, mut p) = MaskedProver::prepare(&a, &b, &c, delay).unwrap();
            for _ in 0..rounds {
                p.round_polynomial().unwrap();
                p.bind(O).unwrap();
            }
            if rounds % 2 == 0 {
                p.round_polynomial().unwrap();
            }
            assert_eq!(p.finish(), Err(Error::Incomplete));
        }
        #[cfg(feature = "parallel")]
        for (count, cutoff) in [(0, 1), (17, 1), (3, 0)] {
            assert!(matches!(
                MaskedProver::prepare_parallel(&a, &b, &c, delay, count, cutoff),
                Err(Error::ResourceLimit)
            ));
        }
    }
}

#[test]
fn zero_running_sum_can_reveal_a_nonzero_round_at_the_handoff() {
    // x3 (1+x3) vanishes on the cube. Its round is X+X² times a prefix.
    // Delay three computes this with dense tables, delay four with byte masks.
    let point = [q(2, 1 << 63), q(0, 1), q(3, 5), q(7, 9), O, q(3, 1)];
    let rows = 0usize..1 << point.len();
    let a = Mle::from_evaluations(rows.clone().map(|i| F2::from(i & 8 != 0)).collect()).unwrap();
    let b = Mle::from_evaluations(
        rows.clone()
            .map(|i| if i & 8 == 0 { B::ONE } else { B::ZERO })
            .collect(),
    )
    .unwrap();
    // The third factor is the product of every coordinate except x3.
    let c =
        Mle::from_evaluations(rows.map(|i| if (i | 8) == 63 { O } else { Z }).collect()).unwrap();
    let circuit = Circuit::from_products(3, &[(O, &[0, 1, 2])]).unwrap();
    let other = point[0] * point[1] * point[2] * point[4] * point[5];
    let openings = [point[3], O + point[3], other];
    for delay in DELAYS {
        let (sum, mut p) = MaskedProver::prepare(&a, &b, &c, delay).unwrap();
        assert_eq!(sum, Z);
        let mut v = Verifier::new(&circuit, point.len(), Z).unwrap();
        let mut prefix = O;
        for (i, r) in point.into_iter().enumerate() {
            let g = p.round_polynomial().unwrap();
            match i {
                0..=2 => assert!(g.coefficients().is_empty()),
                3 => assert_eq!(g.coefficients(), [Z, prefix, prefix]),
                _ => assert_eq!(g.coefficients(), [Z, prefix]),
            }
            v.receive_compressed(CompressedRound::encode(&g, 3).unwrap())
                .unwrap();
            v.bind(r).unwrap();
            p.bind(r).unwrap();
            prefix *= if i == 3 { r * (O + r) } else { r };
            assert_eq!(v.claim(), if i < 3 { Z } else { prefix });
        }
        assert_eq!(p.finish().unwrap(), openings);
        v.finish().unwrap().check(&circuit, &openings).unwrap();
    }
}

#[cfg(feature = "parallel")]
#[test]
fn maximum_worker_limit_and_cutoff_preserve_every_message() {
    let (a, b, c) = columns(8, |i| i.count_ones() % 3 == 1);
    let inputs = [Table::Bit(&a), Table::Base(&b), Table::Extension(&c)];
    let circuit = Circuit::from_products(3, &[(O, &[0, 1, 2])]).unwrap();
    let point: Vec<_> = (0..8).map(|i| q(word(i), word(13 + i))).collect();
    let expected = values(&inputs, &point);
    let claim = kyet_sumcheck::initial_claim(&circuit, 8, &inputs).unwrap();
    for delay in DELAYS {
        for min_pairs in [1, usize::MAX] {
            let (sum, mut prover) =
                MaskedProver::prepare_parallel(&a, &b, &c, delay, 16, min_pairs).unwrap();
            assert_eq!(sum, claim);
            let mut reference = Prover::reference(&circuit, 8, &inputs).unwrap();
            for &r in &point {
                assert_eq!(
                    prover.round_polynomial().unwrap(),
                    reference.round_polynomial().unwrap()
                );
                prover.bind(r).unwrap();
                reference.bind(r).unwrap();
            }
            assert_eq!(prover.finish().unwrap(), expected);
        }
    }
}
