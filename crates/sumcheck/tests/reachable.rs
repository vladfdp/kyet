//! Automatic scheduling must handle unreachable high-degree gates.
use kyet_field::{Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{Circuit, Gate::*, Prover, Table};

#[test]
fn unused_degree_1024_product_and_trailing_gate() {
    let mut gates = vec![Input(0), Input(1)];
    for i in 0..18 {
        gates.push(Mul(i, i));
    }
    gates.extend([Mul(18, 19), Add(0, 1), Mul(20, 0)]);
    assert!(Circuit::<Q>::new(2, gates.clone(), 21).is_err());
    gates[22] = Add(0, 0);
    let c = Circuit::new(2, gates, 21).unwrap();
    let a = Mle::from_evaluations(vec![Q::ZERO, Q::ONE, Q::ONE, Q::ONE]).unwrap();
    let b = Mle::from_evaluations(vec![Q::ONE; 4]).unwrap();
    let tables = [Table::Extension(&a), Table::Extension(&b)];
    let (sum, mut p) = Prover::prepare(&c, 2, &tables).unwrap();
    assert_eq!(sum, Q::ONE);
    assert_eq!(
        p.round_polynomial().unwrap().coefficients(),
        &[Q::ONE, Q::ONE]
    );
    p.bind(Q::ZERO).unwrap();
    assert_eq!(
        p.round_polynomial().unwrap().coefficients(),
        &[Q::ONE, Q::ONE]
    );
    p.bind(Q::ONE).unwrap();
    assert_eq!(p.finish().unwrap(), [Q::ONE; 2]);
}
