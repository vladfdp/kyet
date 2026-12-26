//! Prove (S0 + S1 + S2) W Q while folding only three columns.
//! All data and challenges are public and deterministic in this example.

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{
    Circuit, CompressedRound, Direct, Error, Gate::*, PackedBits, PackedSelectors, Prover, Table,
    Verifier, initial_claim,
};

fn main() -> Result<(), Error> {
    let selectors = [
        [false, true, true, false],
        [true, false, true, false],
        [false, true, false, true],
    ]
    .map(|column| Mle::from_evaluations(column.map(F2::from).to_vec()).unwrap());
    let w =
        Mle::from_evaluations([2, 5, 7, 13].map(|i| B::from_bits(i).unwrap()).to_vec()).unwrap();
    let y = Q::new(B::ZERO, B::ONE);
    let q = Mle::from_evaluations(vec![Q::ZERO, Q::ONE, y, Q::ONE + y]).unwrap();
    let original = Circuit::new(
        5,
        vec![
            Input(0),
            Input(1),
            Input(2),
            Input(3),
            Input(4),
            Add(0, 1),
            Add(5, 2),
            Mul(6, 3),
            Mul(7, 4),
        ],
        8,
    )?;
    let inputs = [
        Table::Bit(&selectors[0]),
        Table::Bit(&selectors[1]),
        Table::Bit(&selectors[2]),
        Table::Base(&w),
        Table::Extension(&q),
    ];
    let sum = initial_claim(&original, 2, &inputs)?;
    let mut verifier = Verifier::new(&original, 2, sum)?;

    // The prover may replace only the sum of selectors. This preserves the
    // polynomial at every point, including non-Boolean challenges.
    let packed = selectors.each_ref().map(PackedBits::pack);
    let group = PackedSelectors::new(&packed.each_ref())?;
    let reduced = Circuit::from_products(3, &[(Q::ONE, &[0, 1, 2])])?;
    let factors = [
        Table::Bit(group.sum()),
        Table::Base(&w),
        Table::Extension(&q),
    ];
    let mut prover = Prover::direct(&reduced, 2, &factors, Some(sum), Direct::Deferred)?;

    for challenge in [y, y + Q::ONE] {
        let message = prover.round_polynomial()?;
        verifier.receive_compressed(CompressedRound::encode(&message, original.degree_bound())?)?;
        // A live verifier samples the challenge only now.
        verifier.bind(challenge)?;
        prover.bind(challenge)?;
    }
    let final_claim = verifier.finish()?;
    let reduced_values = prover.finish()?;
    let mut claimed = group.openings(&final_claim.point)?;
    claimed.extend_from_slice(&reduced_values[1..]);

    // Re-evaluate the five public columns independently. A private-input
    // application would need authenticated openings at this same point.
    let independent: Vec<_> = inputs
        .iter()
        .map(|t| {
            let wide = Mle::from_evaluations((0..4).map(|i| t.value(i)).collect()).unwrap();
            wide.evaluate(&final_claim.point).unwrap()
        })
        .collect();
    assert_eq!(claimed, independent);
    assert_eq!(
        reduced_values[0],
        independent[0] + independent[1] + independent[2]
    );
    final_claim.check(&original, &independent)?;
    println!("Verified five openings with three folded columns.");
    Ok(())
}
