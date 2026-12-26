//! Protocol checks against direct evaluation of the original witness.

mod oracle;

use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{Circuit, Gate::*, Prover, RoundPolynomial, Table, Verifier, initial_claim};
use oracle::{base, indexed, q, remaining, values};

fn mle<F: Field, const N: usize>(entries: [F; N]) -> Mle<F> {
    Mle::from_evaluations(entries.to_vec()).unwrap()
}

fn check(
    circuit: &Circuit<Q>,
    tables: &[Table<'_>],
    point: &[Q],
    expression: impl Fn(&[Q]) -> Q,
) -> Vec<RoundPolynomial<Q>> {
    let n = point.len();
    let sum = remaining(tables, n, &[], &expression);
    assert_eq!(initial_claim(circuit, n, tables).unwrap(), sum);
    let mut prover = Prover::reference(circuit, n, tables).unwrap();
    let mut verifier = Verifier::new(circuit, n, sum).unwrap();
    let mut messages = Vec::new();
    for (i, &challenge) in point.iter().enumerate() {
        let g = prover.round_polynomial().unwrap();
        let d = circuit.degree_bound();
        assert!(g.degree().is_none_or(|degree| degree <= d));
        // Distinct polynomial-basis words, even in characteristic two.
        for j in 0..=d {
            let x = q(j as u64, 0);
            let mut prefix = point[..i].to_vec();
            prefix.push(x);
            assert_eq!(g.evaluate(x), remaining(tables, n, &prefix, &expression));
        }
        verifier.receive_round(g.clone()).unwrap();
        messages.push(g);
        verifier.bind(challenge).unwrap();
        prover.bind(challenge).unwrap();
        assert_eq!(
            verifier.claim(),
            remaining(tables, n, &point[..=i], &expression)
        );
    }
    let expected = values(tables, point);
    let claim = verifier.finish().unwrap();
    assert_eq!(claim.point, point);
    assert_eq!(claim.value, expression(&expected));
    assert_eq!(prover.finish().unwrap(), expected);
    claim.check(circuit, &expected).unwrap();
    messages
}

#[test]
fn shared_reduction_vector() {
    const H: u64 = 1 << 63;
    const D: u64 = 0xc000_0000_0000_005a;
    let a = mle([0, H, 1, 3].map(base));
    let b = mle([false, true, true, false].map(F2::from));
    let tables = [Table::Base(&a), Table::Bit(&b)];
    let circuit = Circuit::new(2, vec![Input(0), Input(1), Mul(0, 1), Add(2, 1)], 3).unwrap();
    let point = [q(2, H), q(0, 1)];
    let messages = check(&circuit, &tables, &point, |x| x[0] * x[1] + x[1]);
    assert_eq!(initial_claim(&circuit, 2, &tables).unwrap(), q(H ^ 1, 0));
    assert_eq!(messages[0].coefficients(), &[Q::ZERO, q(3, 0), q(H ^ 2, 0)]);
    assert_eq!(values(&tables, &[point[0], Q::ZERO]), [q(0x1b, D), q(2, H)]);
    assert_eq!(values(&tables, &[point[0], Q::ONE]), [q(5, 0x1b), q(3, H)]);
    assert_eq!(
        messages[0].evaluate(point[0]),
        q(0x2000_0000_0000_032f, 0xc000_0000_0000_0635)
    );
    assert_eq!(
        messages[1].evaluate(point[1]),
        q(0x2000_0000_0000_057f, 0x2000_0000_0000_09e6)
    );
}

#[test]
fn original_product_and_genuine_cube() {
    let a = mle([0, 1, 8, 3, 7, 42, 1 << 63, 9].map(base));
    let b = mle([1, 3, 9, 7, 21, 12, 0, 3].map(base));
    let circuit = Circuit::new(2, vec![Input(0), Input(1), Mul(0, 1)], 2).unwrap();
    check(
        &circuit,
        &[Table::Base(&a), Table::Base(&b)],
        &[q(3, 9), q(0, 1), q(7, 2)],
        |x| x[0] * x[1],
    );

    let x = mle([Q::ZERO, Q::ONE]);
    let cube = Circuit::new(1, vec![Input(0), Mul(0, 0), Mul(1, 0)], 2).unwrap();
    let messages = check(&cube, &[Table::Extension(&x)], &[q(0, 1)], |v| {
        v[0] * v[0] * v[0]
    });
    assert_eq!(
        messages[0].coefficients(),
        &[Q::ZERO, Q::ZERO, Q::ZERO, Q::ONE]
    );
}

#[test]
fn mixed_inputs_shared_result_and_indexed_products() {
    let s = mle([true, true, false, true].map(F2::from));
    let w = mle([1, 2, 4, 8].map(base));
    let e = mle([q(1, 4), q(3, 7), q(9, 2), q(0, 5)]);
    let tables = [Table::Bit(&s), Table::Base(&w), Table::Extension(&e)];
    let shared = Circuit::new(
        3,
        vec![
            Input(0),
            Input(1),
            Input(2),
            Mul(0, 1),
            Add(3, 2),
            Mul(3, 4),
        ],
        5,
    )
    .unwrap();
    let terms: &[(Q, &[usize])] = &[
        (q(1, 2), &[0, 1]),
        (q(7, 9), &[0, 0, 2]),
        (q(8, 0), &[2]),
        (q(2, 6), &[]),
        (Q::ONE, &[1, 2]),
        (Q::ONE, &[1, 2]),
    ];
    let weighted = Circuit::from_products(3, terms).unwrap();
    assert_eq!(weighted.degree_bound(), 3);
    for point in [[Q::ZERO, Q::ONE], [Q::ONE, q(2, 0)], [q(2, 1), q(9, 13)]] {
        check(&shared, &tables, &point, |x| {
            let sw = x[0] * x[1];
            sw * (sw + x[2])
        });
        check(&weighted, &tables, &point, |x| indexed(terms, x));
    }
    check(
        &weighted,
        &[Table::Extension(&e), Table::Bit(&s), Table::Base(&w)],
        &[q(2, 3), q(3, 4)],
        |x| indexed(terms, x),
    );
}

#[test]
fn zero_variables_constants_and_complete_cancellation() {
    let s = mle([F2::ONE]);
    let w = mle([base(7)]);
    let e = mle([q(0, 2)]);
    let circuit = Circuit::from_products(3, &[(Q::ONE, &[0, 1, 2])]).unwrap();
    let tables = [Table::Bit(&s), Table::Base(&w), Table::Extension(&e)];
    assert!(check(&circuit, &tables, &[], |x| x[0] * x[1] * x[2]).is_empty());
    let constant = Circuit::from_products(0, &[(q(2, 1), &[])]).unwrap();
    check(&constant, &[], &[], |_| q(2, 1));
    let messages = check(&constant, &[], &[q(2, 1), q(1, 3)], |_| q(2, 1));
    assert!(messages[0].coefficients().is_empty());
    assert_eq!(messages[1].coefficients(), &[q(2, 1)]);
    check(
        &Circuit::from_products(0, &[]).unwrap(),
        &[],
        &[Q::ONE],
        |_| Q::ZERO,
    );
    let terms: &[(Q, &[usize])] = &[(Q::ONE, &[0, 0]), (Q::ONE, &[0, 0])];
    let x = mle([Q::ZERO, Q::ONE]);
    let cancel = Circuit::from_products(1, terms).unwrap();
    let messages = check(&cancel, &[Table::Extension(&x)], &[q(1, 2)], |v| {
        indexed(terms, v)
    });
    assert!(messages[0].coefficients().is_empty());
}

#[test]
fn reject_bad_shapes_ids_and_resource_bounds() {
    let x = mle([F2::ZERO, F2::ONE]);
    let circuit = Circuit::<Q>::new(1, vec![Input(0)], 0).unwrap();
    for (n, tables) in [
        (1, vec![]),
        (0, vec![Table::Bit(&x)]),
        (2, vec![Table::Bit(&x)]),
    ] {
        assert!(Prover::reference(&circuit, n, &tables).is_err());
        assert!(Prover::new(&circuit, n, &tables).is_err());
        assert!(Prover::with_claim(&circuit, n, &tables, Q::ZERO).is_err());
        assert!(initial_claim(&circuit, n, &tables).is_err());
    }
    assert!(Circuit::<Q>::new(1, vec![Input(1)], 0).is_err());
    assert!(Circuit::<Q>::new(1, vec![Input(0)], 1).is_err());
    assert!(Circuit::<Q>::new(1, vec![Input(0), Mul(0, 1)], 1).is_err());
    assert!(Circuit::from_products(1, &[(Q::ZERO, &[1])]).is_err());
    let mut gates = vec![Input(0)];
    gates.extend((0..11).map(|i| Mul(i, i)));
    assert!(Circuit::<Q>::new(1, gates, 11).is_err());
    assert!(Verifier::new(&circuit, usize::MAX, Q::ZERO).is_err());
}

#[test]
fn malformed_rounds_and_terminal_values() {
    let x = mle([Q::ZERO, Q::ONE]);
    let tables = [Table::Extension(&x)];
    let circuit = Circuit::new(1, vec![Input(0)], 0).unwrap();
    let start = || Verifier::new(&circuit, 1, Q::ONE).unwrap();
    let mut v = start();
    let t = q(0, 1);
    assert!(v.bind(t).is_err());
    assert!(start().finish().is_err());
    assert!(v.receive_round(RoundPolynomial::zero()).is_err());
    // X + X^(d+1) + X^(d+2) has the right endpoints but exceeds d = 1.
    let excessive = RoundPolynomial::from_coefficients(vec![Q::ZERO, Q::ONE, Q::ONE, Q::ONE]);
    assert!(v.receive_round(excessive).is_err());
    assert!(v.bind(t).is_err());

    let mut p = Prover::reference(&circuit, 1, &tables).unwrap();
    assert!(p.bind(t).is_err());
    assert!(
        Prover::reference(&circuit, 1, &tables)
            .unwrap()
            .finish()
            .is_err()
    );
    let g = p.round_polynomial().unwrap();
    assert!(p.round_polynomial().is_err());
    v.receive_round(g.clone()).unwrap();
    assert!(v.receive_round(g.clone()).is_err());
    p.bind(t).unwrap();
    v.bind(t).unwrap();
    assert!(p.bind(t).is_err());
    assert!(p.round_polynomial().is_err());
    assert!(v.bind(t).is_err());
    assert!(v.receive_round(g.clone()).is_err());
    let terminal = v.finish().unwrap();
    assert!(terminal.check(&circuit, &[]).is_err());
    assert!(terminal.check(&circuit, &[t + Q::ONE]).is_err());
    terminal.check(&circuit, &[t]).unwrap();

    // Constant shifts cancel in the endpoint sum. Independent openings detect them.
    let mut shifted = start();
    shifted.receive_round(&g + &RoundPolynomial::one()).unwrap();
    shifted.bind(t).unwrap();
    assert!(shifted.finish().unwrap().check(&circuit, &[t]).is_err());
}
