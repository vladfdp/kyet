//! Native arithmetic and the unconditional first binding against original vertices.

mod oracle;

use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{Circuit, Options, Prover, Table, Verifier};
use oracle::{base, indexed, q, remaining, values};

#[test]
fn selector_products_and_extension_constants_in_every_column_order() {
    let high = 1 << 63;
    let y = q(0, 1);
    let t = q(2, high);
    let base_column = Mle::from_evaluations([0, high, 1, 3].map(base).to_vec()).unwrap();
    let extension = Mle::from_evaluations(vec![y, t, y + t, Q::ONE]).unwrap();
    let terms: &[(Q, &[usize])] = &[(Q::ONE, &[0, 1, 2]), (y, &[0, 1])];
    let options = Options {
        native: true,
        ..Default::default()
    };
    for terms in [&terms[..1], terms] {
        let c = Circuit::from_products(3, terms).unwrap();
        for mask in 0..16 {
            let bits =
                Mle::from_evaluations((0..4).map(|i| F2::from(mask & (1 << i) != 0)).collect())
                    .unwrap();
            let columns = [
                Table::Bit(&bits),
                Table::Base(&base_column),
                Table::Extension(&extension),
            ];
            for order in [
                [0, 1, 2],
                [0, 2, 1],
                [1, 0, 2],
                [1, 2, 0],
                [2, 0, 1],
                [2, 1, 0],
            ] {
                let tables = order.map(|i| columns[i]);
                let sum = |prefix: &[Q]| remaining(&tables, 2, prefix, &|v| indexed(terms, v));
                for r in [Q::ZERO, Q::ONE, y, t] {
                    let point = [r, y + Q::ONE];
                    let mut prover = Prover::with_options(&c, 2, &tables, options, None).unwrap();
                    let mut full = Prover::reference(&c, 2, &tables).unwrap();
                    let mut verifier = Verifier::new(&c, 2, sum(&[])).unwrap();
                    for (i, &challenge) in point.iter().enumerate() {
                        let g = prover.round_polynomial().unwrap();
                        assert_eq!(g, full.round_polynomial().unwrap());
                        assert!(g.degree().is_none_or(|d| d <= 3));
                        for x in [Q::ZERO, Q::ONE, y, t] {
                            let mut prefix = point;
                            prefix[i] = x;
                            assert_eq!(g.evaluate(x), sum(&prefix[..=i]));
                        }
                        verifier.receive_round(g).unwrap();
                        verifier.bind(challenge).unwrap();
                        prover.bind(challenge).unwrap();
                        full.bind(challenge).unwrap();
                        assert_eq!(verifier.claim(), sum(&point[..=i]));
                    }
                    let expected = values(&tables, &point);
                    assert_eq!(prover.finish().unwrap(), expected);
                    assert_eq!(full.finish().unwrap(), expected);
                    verifier.finish().unwrap().check(&c, &expected).unwrap();
                }
            }
        }
    }
}
