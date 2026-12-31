//! Exercise the full option matrix on short proofs and compare every message.

mod oracle;

use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{
    Circuit, CompressedRound, Gate::*, Options, ProductKernel::*, Prover, Table, Verifier,
};
use oracle::{base, indexed, q, remaining, values};

fn compare(c: &Circuit<Q>, tables: &[Table<'_>], point: &[Q], terms: &[(Q, &[usize])]) {
    let n = point.len();
    let d = c.degree_bound();
    let evaluate = |prefix: &[Q]| remaining(tables, n, prefix, &|v| indexed(terms, v));
    let claims: Vec<_> = (0..=n).map(|i| evaluate(&point[..i])).collect();
    let inputs = values(tables, point);

    // Check d+1 point values first, then compare coefficients including normalization.
    let mut reference = Prover::reference(c, n, tables).unwrap();
    let mut messages = Vec::new();
    for (i, &r) in point.iter().enumerate() {
        let g = reference.round_polynomial().unwrap();
        assert!(g.degree().is_none_or(|degree| degree <= d));
        for j in 0..=d {
            let x = q(j as u64, 0);
            let mut prefix = point[..i].to_vec();
            prefix.push(x);
            assert_eq!(g.evaluate(x), evaluate(&prefix));
        }
        messages.push(g);
        reference.bind(r).unwrap();
    }
    assert_eq!(reference.finish().unwrap(), inputs);

    for product in [
        Schoolbook,
        QuadraticThree,
        QuadraticClaim,
        CubicClaim,
        CubicAlpha,
        Interpolate,
    ] {
        for mask in 0..64 {
            let options = Options {
                schedule: mask & 1 != 0,
                prune: mask & 2 != 0,
                squares: mask & 4 != 0,
                native: mask & 8 != 0,
                fuse: mask & 16 != 0,
                product,
            };
            let claim = (mask & 32 != 0).then_some(claims[0]);
            let mut prover = Prover::with_options(c, n, tables, options, claim).unwrap();
            let mut full = Verifier::new(c, n, claims[0]).unwrap();
            let mut compact = Verifier::new(c, n, claims[0]).unwrap();
            for (i, &r) in point.iter().enumerate() {
                // A cached polynomial is not yet a sent message.
                assert!(prover.bind(r).is_err());
                let g = prover.round_polynomial().unwrap();
                assert_eq!(g, messages[i], "{product:?}, mask {mask}, round {i}");
                assert!(prover.round_polynomial().is_err());
                compact
                    .receive_compressed(CompressedRound::encode(&g, d).unwrap())
                    .unwrap();
                full.receive_round(g).unwrap();
                full.bind(r).unwrap();
                compact.bind(r).unwrap();
                assert_eq!(full.claim(), claims[i + 1]);
                assert_eq!(compact.claim(), claims[i + 1]);
                prover.bind(r).unwrap();
            }
            assert!(prover.round_polynomial().is_err());
            assert!(prover.bind(Q::ZERO).is_err());
            assert_eq!(prover.finish().unwrap(), inputs);
            let terminal = compact.finish().unwrap();
            assert_eq!(terminal, full.finish().unwrap());
            assert_eq!(terminal.point, point);
            terminal.check(c, &inputs).unwrap();
        }
    }
}

#[test]
fn all_kernel_combinations_and_fallbacks() {
    let point = [q(2, 1 << 63), q(0, 1), q(7, 9)];
    let s = Mle::from_evaluations(
        [false, true, true, true, false, false, true, false]
            .map(F2::from)
            .to_vec(),
    )
    .unwrap();
    let w = Mle::from_evaluations([0, 1 << 63, 1, 3, 5, 7, 19, 13].map(base).to_vec()).unwrap();
    let e = Mle::from_evaluations((0..8).map(|i| q(3 * i, i + 1)).collect()).unwrap();
    let tables = [Table::Bit(&s), Table::Base(&w), Table::Extension(&e)];
    let one = Q::ONE;
    let y = q(0, 1);
    let gates = vec![
        Input(0),
        Input(1),
        Input(2),
        Mul(0, 1),
        Mul(3, 2),
        Mul(1, 1),
        Mul(5, 2),
        Add(5, 6),
        Constant(y),
        Mul(8, 7),
        Mul(3, 3),
        Add(4, 4),
    ];
    // Earlier roots also test that unreachable gates do not change the result.
    let test = |root, terms: &[(Q, &[usize])]| {
        let c = Circuit::new(3, gates.clone(), root).unwrap();
        compare(&c, &tables, &point, terms);
    };
    test(1, &[(one, &[1])]);
    test(3, &[(one, &[0, 1])]);
    test(4, &[(one, &[0, 1, 2])]);
    test(5, &[(one, &[1, 1])]);
    test(6, &[(one, &[1, 1, 2])]);
    test(9, &[(y, &[1, 1]), (y, &[1, 1, 2])]);
    test(10, &[(one, &[0, 0, 1, 1])]);
    test(11, &[]);
    let cube = Circuit::new(1, vec![Input(0), Mul(0, 0), Mul(1, 0)], 2).unwrap();
    for n in 0..=2 {
        let t = Mle::from_evaluations(w.evaluations()[..1 << n].to_vec()).unwrap();
        compare(&cube, &[Table::Base(&t)], &point[..n], &[(one, &[0, 0, 0])]);
    }
    let constant = Circuit::new(0, vec![Constant(y)], 0).unwrap();
    for n in 0..=3 {
        compare(&constant, &[], &point[..n], &[(y, &[])]);
    }
}

#[test]
fn rejected_challenges_cannot_consume_or_change_a_cached_round() {
    use kyet_sumcheck::Error;

    // S=x0*x1*x2, W=1, Q=y. Every message is linear despite bound three.
    let one = Q::ONE;
    let zero = Q::ZERO;
    let y = q(0, 1);
    let s = Mle::from_evaluations((0..8).map(|i| F2::from(i == 7)).collect()).unwrap();
    let w = Mle::from_evaluations(vec![base(1); 8]).unwrap();
    let e = Mle::from_evaluations(vec![y; 8]).unwrap();
    let tables = [Table::Bit(&s), Table::Base(&w), Table::Extension(&e)];
    let c = Circuit::from_products(3, &[(one, &[0, 1, 2])]).unwrap();
    let options = Options {
        native: true,
        fuse: true,
        product: CubicClaim,
        ..Default::default()
    };
    for hint in [None, Some(y)] {
        let mut p = Prover::with_options(&c, 3, &tables, options, hint).unwrap();
        let mut v = Verifier::new(&c, 3, y).unwrap();
        let mut prefix = one;
        for r in [q(2, 1 << 63), y, y + one] {
            // Attempt different challenges from the one actually accepted.
            for rejected in [zero, one] {
                assert_eq!(p.bind(rejected), Err(Error::MissingRound));
            }
            let g = p.round_polynomial().unwrap();
            assert_eq!(g.coefficients(), &[zero, prefix * y]);
            assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
            assert!(
                v.receive_compressed(CompressedRound::from_elements(vec![zero; 2]))
                    .is_err()
            );
            assert_eq!(v.bind(zero), Err(Error::MissingRound));
            let message = CompressedRound::encode(&g, 3).unwrap();
            assert_eq!(message.elements(), &[zero; 3]);
            v.receive_compressed(message).unwrap();
            v.bind(r).unwrap();
            p.bind(r).unwrap();
            prefix *= r;
            assert_eq!(v.claim(), prefix * y);
        }
        let expected = [prefix, one, y];
        assert_eq!(p.finish().unwrap(), expected);
        v.finish().unwrap().check(&c, &expected).unwrap();
    }
}
