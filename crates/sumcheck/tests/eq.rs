//! Structured equality against the ordinary three-input circuit and direct evaluation.

use kyet_field::{Binary64 as B, Field, Quadratic128 as Q};
use kyet_polynomial::{
    MultilinearEvaluationPolynomial as Mle, MultilinearPoly, UnivariatePoly, equality_hypercube,
    evaluate_equality,
};
use kyet_sumcheck::{
    Circuit, EqualityMode, EqualityProver, Error, Prover, Table, Verifier, initial_claim,
};

const MODES: [EqualityMode; 2] = [EqualityMode::Split, EqualityMode::Stream];
const O: Q = Q::ONE;
const Z: Q = Q::ZERO;
const Y: Q = Q::new(B::ZERO, B::ONE);

fn check(a: &Mle<Q>, b: &Mle<Q>, z: &[Q], r: &[Q]) {
    let n = z.len();
    let circuit = Circuit::from_products(3, &[(O, &[0, 1, 2])]).unwrap();
    let eq = Mle::from_evaluations(equality_hypercube(z).unwrap()).unwrap();
    let columns = [
        Table::Extension(a),
        Table::Extension(b),
        Table::Extension(&eq),
    ];
    let sum = initial_claim(&circuit, n, &columns).unwrap();
    let openings = [
        a.evaluate(r).unwrap(),
        b.evaluate(r).unwrap(),
        evaluate_equality(z, r).unwrap(),
    ];
    let mut dense = Prover::reference(&circuit, n, &columns).unwrap();
    let mut verifier = Verifier::new(&circuit, n, sum).unwrap();
    let mut provers = MODES.map(|mode| EqualityProver::new(a, b, z, mode).unwrap());
    for (i, &challenge) in r.iter().enumerate() {
        let expected = dense.round_polynomial().unwrap();
        // Check a full set of points independently of the equality tables.
        if n <= 4 {
            for x in [Z, O, Y, O + Y] {
                let mut value = Z;
                for suffix in 0..1usize << (n - i - 1) {
                    let mut point = r.to_vec();
                    point[i] = x;
                    for (j, bit) in point[i + 1..].iter_mut().enumerate() {
                        *bit = if suffix & (1 << j) == 0 { Z } else { O };
                    }
                    value += a.evaluate(&point).unwrap()
                        * b.evaluate(&point).unwrap()
                        * evaluate_equality(z, &point).unwrap();
                }
                assert_eq!(expected.evaluate(x), value);
            }
        }
        for prover in &mut provers {
            assert_eq!(prover.bind(O + challenge), Err(Error::MissingRound));
            assert_eq!(prover.sum(), verifier.claim());
            assert_eq!(prover.round_polynomial().unwrap(), expected);
            assert_eq!(prover.round_polynomial(), Err(Error::PendingRound));
            assert_eq!(prover.sum(), verifier.claim());
            prover.bind(challenge).unwrap();
        }
        verifier.receive_round(expected).unwrap();
        verifier.bind(challenge).unwrap();
        dense.bind(challenge).unwrap();
    }
    for mut prover in provers {
        assert_eq!(prover.sum(), verifier.claim());
        assert_eq!(prover.bind(Y), Err(Error::Finished));
        assert_eq!(prover.round_polynomial(), Err(Error::Finished));
        assert_eq!(prover.finish().unwrap(), openings);
    }
    assert_eq!(dense.finish().unwrap(), openings);
    let terminal = verifier.finish().unwrap();
    assert_eq!(terminal.point, r);
    terminal.check(&circuit, &openings).unwrap();
}

#[test]
fn odd_and_even_splits_match_every_dense_message() {
    let mut seed = 0x37be_faa8_93d2_9234u64;
    let mut word = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        B::from_bits(seed).unwrap()
    };
    let mut values = |n: usize| (0..n).map(|_| Q::new(word(), word())).collect::<Vec<_>>();
    for n in 0..=9 {
        let a = Mle::from_evaluations(values(1 << n)).unwrap();
        let b = Mle::from_evaluations(values(1 << n)).unwrap();
        let z = values(n);
        let r = values(n);
        check(&a, &b, &z, &r);
        if n != 0 {
            let mut cancelled = r;
            cancelled[n / 2] = O + z[n / 2];
            check(&a, &a, &z, &cancelled);
        }
    }
}

#[test]
fn all_boolean_suffixes_and_zero_prefixes_still_open_both_inputs() {
    let a = Mle::from_evaluations(vec![Y, Z, O, Y + O, Y, Y, O, O]).unwrap();
    let b = Mle::from_evaluations(vec![O, Y, Z, Z, Y, Y + O, O, Y]).unwrap();
    let point = |vertex: usize| [1, 2, 4].map(|mask| if vertex & mask == 0 { Z } else { O });
    for z in 0..8 {
        for r in 0..8 {
            check(&a, &b, &point(z), &point(r));
        }
        check(&a, &b, &point(z), &[Y, Z, O + Y]);
    }
    check(&a, &b, &[Y, Z, O], &[O + Y, Y, Y]);
}

#[test]
fn invalid_dimensions_and_early_finish() {
    let a = Mle::from_evaluations(vec![Z, O]).unwrap();
    let b = Mle::from_evaluations(vec![O]).unwrap();
    for mode in MODES {
        for (x, y) in [(&a, &b), (&b, &a), (&b, &b)] {
            assert!(matches!(
                EqualityProver::new(x, y, &[Y], mode),
                Err(Error::Dimension)
            ));
        }
        let huge = [O; usize::BITS as usize];
        assert!(matches!(
            EqualityProver::new(&a, &a, &huge, mode),
            Err(Error::ResourceLimit)
        ));
        let mut p = EqualityProver::new(&a, &a, &[Y], mode).unwrap();
        assert_eq!(p.sum(), Y);
        // H(X) = X²(1 + Y + X) uses the ordinary square away from the cube.
        assert_eq!(
            p.round_polynomial().unwrap().coefficients(),
            [Z, Z, O + Y, O]
        );
        assert_eq!(p.finish(), Err(Error::Incomplete));
    }
}
