//! Exercise the public policy and the pinned reference from a no_std client.

#![no_std]

extern crate alloc;

use alloc::vec;
use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{Circuit, Error, Gate::*, Prover, Table, Verifier};

#[test]
fn public_constructors_agree_on_nonfinal_roots_and_unbalanced_inputs() {
    let mut seed = 0xc162_f07e_2269_3d85u64;
    let mut next = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        B::from_bits(seed).unwrap()
    };
    let w = [next(), next(), next(), next()];
    let e = core::array::from_fn::<_, 4, _>(|_| Q::new(next(), next()));
    let point = [Q::new(next(), next()), Q::new(next(), next())];
    let selector = Mle::from_evaluations(vec![F2::ZERO, F2::ONE, F2::ONE, F2::ZERO]).unwrap();
    let base = Mle::from_evaluations(w.to_vec()).unwrap();
    let ext = Mle::from_evaluations(e.to_vec()).unwrap();
    let tables = [
        Table::Bit(&selector),
        Table::Base(&base),
        Table::Extension(&ext),
    ];

    let values = |x: Q, y: Q| {
        let weights = [
            (Q::ONE + x) * (Q::ONE + y),
            x * (Q::ONE + y),
            (Q::ONE + x) * y,
            x * y,
        ];
        let dot = |v: [Q; 4]| (0..4).fold(Q::ZERO, |s, i| s + weights[i] * v[i]);
        [x + y, dot(w.map(|a| Q::new(a, B::ZERO))), dot(e)]
    };
    let gates = vec![
        Input(2),
        Input(1),
        Input(0),
        Mul(0, 1),
        Mul(2, 3),
        Mul(1, 1),
        Add(2, 5),
        Mul(6, 0),
        Add(7, 3),
        Mul(5, 5),
        Mul(9, 9),
        Mul(10, 10),
        Mul(11, 2),
        Constant(Q::ONE),
    ];
    let check = |root: usize, degree: usize, expression: fn([Q; 3]) -> Q| {
        let c = Circuit::new(3, gates.clone(), root).unwrap();
        assert_eq!(c.degree_bound(), degree);
        let suffix = |x| expression(values(x, Q::ZERO)) + expression(values(x, Q::ONE));
        let sum = suffix(Q::ZERO) + suffix(Q::ONE);
        let mut reference = Prover::reference(&c, 2, &tables).unwrap();
        let mut provers = [
            Prover::new(&c, 2, &tables).unwrap(),
            Prover::with_claim(&c, 2, &tables, sum).unwrap(),
        ];
        let mut v = Verifier::new(&c, 2, sum).unwrap();
        for (i, r) in point.into_iter().enumerate() {
            let g = reference.round_polynomial().unwrap();
            for j in 0..=degree {
                let x = Q::new(B::from_bits(j as u64).unwrap(), B::ZERO);
                let expected = if i == 0 {
                    suffix(x)
                } else {
                    expression(values(point[0], x))
                };
                assert_eq!(g.evaluate(x), expected);
            }
            for p in &mut provers {
                assert_eq!(p.bind(r), Err(Error::MissingRound));
                assert_eq!(p.round_polynomial().unwrap(), g);
            }
            v.receive_round(g).unwrap();
            v.bind(r).unwrap();
            reference.bind(r).unwrap();
            for p in &mut provers {
                p.bind(r).unwrap();
            }
        }
        let expected = values(point[0], point[1]);
        for p in provers.into_iter().chain([reference]) {
            assert_eq!(p.finish().unwrap(), expected);
        }
        v.finish().unwrap().check(&c, &expected).unwrap();
    };
    check(0, 1, |[_, _, e]| e);
    check(3, 2, |[_, w, e]| w * e);
    check(4, 3, |[s, w, e]| s * w * e);
    check(5, 2, |[_, w, _]| w * w);
    check(8, 3, |[s, w, e]| (s + w * w) * e + w * e);
    check(9, 4, |[_, w, _]| w.pow(4));
    check(11, 16, |[_, w, _]| w.pow(16));
    check(12, 17, |[s, w, _]| s * w.pow(16));
    check(13, 0, |_| Q::ONE);
}
