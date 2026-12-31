//! Direct weighted dot products against separate full-convolution proofs.

mod oracle;

use kyet_field::{Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{Batch, Circuit, Error, Gate::*, Prover, RoundPolynomial, Table};
use oracle::{base, indexed, q, remaining, values};

#[test]
fn shared_disjoint_and_repeated_products_preserve_weighted_coefficients() {
    // Includes swapped factors, a square, a duplicate gate reading the
    // same input ID, two claims on one gate, and an unused input column.
    let gates = vec![
        Input(0),
        Input(1),
        Input(2),
        Input(3),
        Input(0),
        Mul(0, 1),
        Mul(2, 4),
        Mul(2, 2),
        Mul(1, 0),
        Mul(2, 3),
        Add(5, 6),
    ];
    let graph = Circuit::new(5, gates, 10).unwrap();
    let ids = [5, 6, 7, 8, 9, 6];
    let products = [[0, 1], [2, 0], [2, 2], [1, 0], [2, 3], [2, 0]];
    let separate = products.map(|pair| Circuit::from_products(5, &[(Q::ONE, &pair)]).unwrap());
    let point = [q(3, 5), Q::ONE, Q::ZERO, q(1, 1 << 63), q(0, 1)];
    for n in 0..=point.len() {
        let inputs: [_; 5] = core::array::from_fn(|j| {
            let entries = (0..1u64 << n)
                .map(|i| base((i + 11 * j as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)))
                .collect();
            Mle::from_evaluations(entries).unwrap()
        });
        let tables = inputs.each_ref().map(Table::Base);
        let claims: Vec<_> = ids
            .iter()
            .zip(&products)
            .map(|(&id, &[a, b])| (id, remaining(&tables, n, &[], &|v| v[a] * v[b])))
            .collect();
        let fixed = Batch::new(&graph, n, &claims).unwrap();
        let r = q(7, 11);
        let s = q(2, 1 << 63);
        for weights in [
            [r, s, q(0, 1), Q::ZERO, Q::ONE, r],
            [r, s, Q::ZERO, r, Q::ZERO, s], // Both pairs cancel.
            [Q::ZERO; 6],                   // Algebraic edge case, never choose these deliberately.
        ] {
            let terms: Vec<_> = products
                .iter()
                .zip(weights)
                .map(|(pair, weight)| (weight, pair.as_slice()))
                .collect();
            let expr = |x: &[Q]| indexed(&terms, x);
            let products = fixed.combine_products(&weights).unwrap();
            let combined = products.statement();
            assert_eq!(combined.claim(), remaining(&tables, n, &[], &expr));
            let mut v = combined.verifier().unwrap();
            let mut p = products.prover(&tables).unwrap();
            let mut serial: Vec<_> = separate
                .iter()
                .map(|c| Prover::reference(c, n, &tables).unwrap())
                .collect();
            for (i, &challenge) in point[..n].iter().enumerate() {
                assert_eq!(p.bind(challenge), Err(Error::MissingRound));
                let g = p.round_polynomial().unwrap();
                assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
                let mut expected = [Q::ZERO; 3];
                for (other, weight) in serial.iter_mut().zip(weights) {
                    let term = other.round_polynomial().unwrap();
                    for (dst, &x) in expected.iter_mut().zip(term.coefficients()) {
                        *dst += weight * x;
                    }
                    other.bind(challenge).unwrap();
                }
                assert_eq!(g, RoundPolynomial::from_coefficients(expected.to_vec()));
                for x in [Q::ZERO, Q::ONE, q(0, 1)] {
                    let mut prefix = point[..i].to_vec();
                    prefix.push(x);
                    assert_eq!(g.evaluate(x), remaining(&tables, n, &prefix, &expr));
                }
                v.receive_round(g).unwrap();
                p.bind(challenge).unwrap();
                v.bind(challenge).unwrap();
                assert_eq!(v.claim(), remaining(&tables, n, &point[..=i], &expr));
            }
            assert_eq!(p.round_polynomial(), Err(Error::Finished));
            assert_eq!(p.bind(r), Err(Error::Finished));
            let opening = values(&tables, &point[..n]);
            assert_eq!(p.finish().unwrap(), opening);
            let terminal = v.finish().unwrap();
            combined.check(&terminal, &opening).unwrap();
            assert_eq!(
                combined.check(&terminal, &opening[..4]),
                Err(Error::InputCount)
            );
        }
    }
}

#[test]
fn reject_incompatible_gates_fields_and_wrong_shapes() {
    let c = Circuit::new(1, vec![Input(0), Mul(0, 0), Add(0, 1), Mul(0, 1)], 1).unwrap();
    for gate in [0, 2, 3] {
        let claims = [(gate, Q::ZERO)];
        let fixed = Batch::new(&c, 1, &claims).unwrap();
        assert_eq!(
            fixed.combine_products(&[Q::ZERO]).unwrap_err(),
            Error::InvalidGate
        );
    }
    let claims = [(1, Q::ONE)];
    let fixed = Batch::new(&c, 1, &claims).unwrap();
    assert_eq!(fixed.combine_products(&[]).unwrap_err(), Error::InputCount);
    let products = fixed.combine_products(&[q(13, 9)]).unwrap();
    assert!(matches!(products.prover(&[]), Err(Error::InputCount)));
    let wide = Mle::from_evaluations(vec![Q::ZERO, Q::ONE]).unwrap();
    assert!(matches!(
        products.prover(&[Table::Extension(&wide)]),
        Err(Error::InvalidInput)
    ));
    let short = Mle::from_evaluations(vec![base(4)]).unwrap();
    assert!(matches!(
        products.prover(&[Table::Base(&short)]),
        Err(Error::Dimension)
    ));
    let a = Mle::from_evaluations(vec![base(0), base(1)]).unwrap();
    assert_eq!(
        products.prover(&[Table::Base(&a)]).unwrap().finish(),
        Err(Error::Incomplete)
    );
}

#[test]
fn wrong_supplied_sum_does_not_replace_the_terminal_opening() {
    let c = Circuit::new(1, vec![Input(0), Mul(0, 0)], 1).unwrap();
    let claims = [(1, Q::ZERO)];
    let products = Batch::new(&c, 1, &claims)
        .unwrap()
        .combine_products(&[Q::ONE])
        .unwrap();
    let a = Mle::from_evaluations(vec![base(0), base(1)]).unwrap();
    let tables = [Table::Base(&a)];
    let mut p = products.prover(&tables).unwrap();
    let mut v = products.statement().verifier().unwrap();
    v.receive_round(p.round_polynomial().unwrap()).unwrap();
    let r = q(0, 1);
    v.bind(r).unwrap();
    p.bind(r).unwrap();
    assert_eq!(p.finish().unwrap(), [r]);
    assert_eq!(
        products.statement().check(&v.finish().unwrap(), &[r]),
        Err(Error::Terminal)
    );
}
