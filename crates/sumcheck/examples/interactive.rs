//! Deterministic walkthrough with a public witness.
//!
//! Real challenges must be unpredictable when the message is fixed. The
//! verifier here has the original witness, so no opening proof is needed.

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{Circuit, Error, Gate::*, Prover, Table, Verifier};

fn main() -> Result<(), Error> {
    let y = Q::new(B::ZERO, B::ONE);
    let s = Mle::from_evaluations(vec![F2::ZERO, F2::ONE, F2::ONE, F2::ZERO]).unwrap();
    let w = Mle::from_evaluations(vec![B::ZERO, B::ONE, B::ONE, B::ZERO]).unwrap();
    let e = Mle::from_evaluations(vec![Q::ZERO, y, Q::ONE, y]).unwrap();
    let tables = [Table::Bit(&s), Table::Base(&w), Table::Extension(&e)];

    // S * W * E + S * W has nonzero contribution only at vertex (1, 0).
    let circuit = Circuit::new(
        3,
        vec![
            Input(0),
            Input(1),
            Input(2),
            Mul(0, 1),
            Mul(3, 2),
            Add(4, 3),
        ],
        5,
    )?;
    let mut prover = Prover::new(&circuit, 2, &tables)?;
    let mut verifier = Verifier::new(&circuit, 2, y + Q::ONE)?;
    for challenge in [y, y + Q::ONE] {
        let g = prover.round_polynomial()?;
        println!("Ascending coefficients {:?}", g.coefficients());
        verifier.receive_round(g)?;
        verifier.bind(challenge)?;
        prover.bind(challenge)?;
    }
    let claim = verifier.finish()?;
    // S(x) = x_0 + x_1 in characteristic two. Read W and E independently.
    let values = [
        claim.point[0] + claim.point[1],
        w.evaluate_ext(&claim.point).unwrap(),
        e.evaluate(&claim.point).unwrap(),
    ];
    claim.check(&circuit, &values)?;
    assert_eq!(prover.finish()?, values);
    println!("Verified value {:?} at {:?}", claim.value, claim.point);
    Ok(())
}
