//! Fusion must preserve both the message sequence and the challenge boundary.

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{Circuit, Error, Gate, Options, Prover, Table, Verifier, initial_claim};

fn exercise(circuit: &Circuit<Q>, tables: &[Table<'_>], point: &[Q], expected: &[Q]) {
    let n = point.len();
    let sum = initial_claim(circuit, n, tables).unwrap();
    let make = |fuse| {
        Prover::with_options(
            circuit,
            n,
            tables,
            Options {
                fuse,
                ..Default::default()
            },
            None,
        )
        .unwrap()
    };
    let mut separate = make(false);
    let mut fused = make(true);
    let mut verifier = Verifier::new(circuit, n, sum).unwrap();
    for &r in point {
        // Even a cached message cannot be bound before delivery.
        assert_eq!(fused.bind(r), Err(Error::MissingRound));
        let g = fused.round_polynomial().unwrap();
        assert_eq!(g, separate.round_polynomial().unwrap());
        assert_eq!(fused.round_polynomial(), Err(Error::PendingRound));
        verifier.receive_round(g).unwrap();
        fused.bind(r).unwrap();
        separate.bind(r).unwrap();
        verifier.bind(r).unwrap();
    }
    assert_eq!(fused.round_polynomial(), Err(Error::Finished));
    assert_eq!(fused.bind(Q::ZERO), Err(Error::Finished));
    assert_eq!(fused.finish().unwrap(), expected);
    assert_eq!(separate.finish().unwrap(), expected);
    let terminal = verifier.finish().unwrap();
    assert_eq!(terminal.point, point);
    terminal.check(circuit, expected).unwrap();
}

#[test]
fn four_entries_switch_once_then_bind_the_cached_round() {
    let b = |v| B::from_bits(v).unwrap();
    let y = Q::new(B::ZERO, B::ONE);
    let a = Mle::from_evaluations(vec![B::ZERO, b(1 << 63), B::ONE, b(3)]).unwrap();
    let bits = Mle::from_evaluations(vec![F2::ZERO, F2::ONE, F2::ONE, F2::ZERO]).unwrap();
    let circuit = Circuit::from_products(2, &[(Q::ONE, &[0, 1]), (Q::ONE, &[1])]).unwrap();
    let r = Q::new(b(2), b(1 << 63));
    let a0 = Q::new(b(0x1b), b(0xc00000000000005a));
    let a1 = Q::new(b(5), b(0x1b));
    exercise(
        &circuit,
        &[Table::Base(&a), Table::Bit(&bits)],
        &[r, y],
        &[a0 + y * (a1 - a0), r + y],
    );
}

#[test]
fn terminal_only_binding_and_empty_input_circuits() {
    let y = Q::new(B::ZERO, B::ONE);
    let column = Mle::from_evaluations(vec![F2::ONE, F2::ZERO]).unwrap();
    let circuit = Circuit::new(1, vec![Gate::Input(0)], 0).unwrap();
    exercise(&circuit, &[Table::Bit(&column)], &[y], &[Q::ONE + y]);

    let constant = Circuit::new(0, vec![Gate::Constant(y)], 0).unwrap();
    for n in 0..=4 {
        exercise(&constant, &[], &[y; 4][..n], &[]);
    }
}

#[test]
fn cached_last_round_does_not_finish_the_protocol() {
    let column = Mle::from_evaluations(vec![B::ONE; 4]).unwrap();
    let tables = [Table::Base(&column)];
    let circuit = Circuit::new(1, vec![Gate::Input(0)], 0).unwrap();
    let mut prover = Prover::with_options(
        &circuit,
        2,
        &tables,
        Options {
            fuse: true,
            ..Default::default()
        },
        Some(Q::ZERO),
    )
    .unwrap();
    prover.round_polynomial().unwrap();
    prover.bind(Q::ONE).unwrap();
    assert_eq!(prover.finish(), Err(Error::Incomplete));
}
