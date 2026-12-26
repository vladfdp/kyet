//! First-message preparation must preserve the public round order.
use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{Circuit, Error, Gate::*, Prover, Table, initial_claim};
#[test]
fn preparation_does_not_send_a_round() {
    let y = Q::new(B::ZERO, B::ONE);
    let s = Mle::from_evaluations(vec![F2::ONE, F2::ZERO, F2::ONE, F2::ONE]).unwrap();
    let w = Mle::from_evaluations(vec![B::ZERO, B::ONE, B::ONE, B::ONE]).unwrap();
    let x = Mle::from_evaluations(vec![y, Q::ONE, Q::ZERO, y + Q::ONE]).unwrap();
    let t = [Table::Bit(&s), Table::Base(&w), Table::Extension(&x)];
    let gates = vec![
        Input(0),
        Input(1),
        Input(2),
        Mul(0, 1),
        Mul(2, 3),
        Mul(1, 1),
        Add(4, 5),
        Constant(y),
        Add(6, 6),
    ];
    for output in 0..gates.len() {
        let c = Circuit::new(3, gates.clone(), output).unwrap();
        let (sum, mut p) = Prover::prepare(&c, 2, &t).unwrap();
        assert_eq!(sum, initial_claim(&c, 2, &t).unwrap());
        let mut r = Prover::reference(&c, 2, &t).unwrap();
        for challenge in [y, y + Q::ONE] {
            assert_eq!(p.bind(challenge), Err(Error::MissingRound));
            assert_eq!(p.round_polynomial(), r.round_polynomial());
            assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
            p.bind(challenge).unwrap();
            r.bind(challenge).unwrap();
        }
        assert_eq!(p.finish(), r.finish());
        assert!(matches!(Prover::prepare(&c, 1, &t), Err(Error::Dimension)));
    }
}
#[test]
fn constant_and_empty_witness() {
    let c = Circuit::new(0, vec![Constant(Q::ONE)], 0).unwrap();
    for n in 0..4 {
        let (s, mut p) = Prover::prepare(&c, n, &[]).unwrap();
        assert_eq!(s, if n == 0 { Q::ONE } else { Q::ZERO });
        for i in 0..n {
            let g = p.round_polynomial().unwrap();
            assert_eq!(
                g.coefficients(),
                if i + 1 == n { &[Q::ONE][..] } else { &[][..] }
            );
            p.bind(Q::ONE).unwrap();
        }
        assert_eq!(p.round_polynomial(), Err(Error::Finished));
        assert!(p.finish().unwrap().is_empty());
    }
}
