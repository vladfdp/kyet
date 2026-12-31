//! Compare every batched message with separate proofs and direct enumeration.

mod oracle;

use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{
    Batch, Circuit, Error, EvaluationClaim, Gate::*, Prover, RoundPolynomial, Table,
};
use oracle::{base, indexed, q, remaining, values};

// Each selected gate represents one independently specified unweighted monomial.
fn compare(
    circuit: &Circuit<Q>,
    terms: &[(usize, &[usize])],
    tables: &[Table<'_>],
    weights: &[Q],
    point: &[Q],
) {
    let n = point.len();
    let separate: Vec<_> = terms
        .iter()
        .map(|&(_, ids)| Circuit::from_products(tables.len(), &[(Q::ONE, ids)]).unwrap())
        .collect();
    let claims: Vec<_> = terms
        .iter()
        .map(|&(id, ids)| {
            (
                id,
                remaining(tables, n, &[], &|v| indexed(&[(Q::ONE, ids)], v)),
            )
        })
        .collect();
    let fixed = Batch::new(circuit, n, &claims).unwrap();
    let weighted: Vec<_> = terms
        .iter()
        .zip(weights)
        .map(|(&(_, ids), &w)| (w, ids))
        .collect();
    let expected = |prefix: &[Q]| remaining(tables, n, prefix, &|v| indexed(&weighted, v));
    let degree = terms.iter().map(|(_, ids)| ids.len()).max().unwrap();
    for combined in [
        fixed.combine(weights).unwrap(),
        fixed.combine_factored(weights).unwrap(),
    ] {
        assert_eq!(combined.claim(), expected(&[]));
        assert_eq!(combined.circuit().degree_bound(), degree);
        let mut serial: Vec<_> = separate
            .iter()
            .map(|c| Prover::reference(c, n, tables).unwrap())
            .collect();
        let mut p = combined.prover(tables).unwrap();
        let mut v = combined.verifier().unwrap();
        for (i, &r) in point.iter().enumerate() {
            let g = p.round_polynomial().unwrap();
            let mut coefficients = vec![Q::ZERO; degree + 1];
            for (s, &w) in serial.iter_mut().zip(weights) {
                let single = s.round_polynomial().unwrap();
                for (sum, &c) in coefficients.iter_mut().zip(single.coefficients()) {
                    *sum += w * c;
                }
                s.bind(r).unwrap();
            }
            assert_eq!(g, RoundPolynomial::from_coefficients(coefficients));
            let mut prefix = point[..=i].to_vec();
            for j in 0..=degree {
                prefix[i] = q(j as u64, 0);
                assert_eq!(g.evaluate(prefix[i]), expected(&prefix));
            }
            v.receive_round(g).unwrap();
            v.bind(r).unwrap();
            p.bind(r).unwrap();
            assert_eq!(v.claim(), expected(&point[..=i]));
        }
        let terminal = v.finish().unwrap();
        assert_eq!(terminal.point, point);
        let openings = values(tables, point);
        assert_eq!(p.finish().unwrap(), openings);
        for s in serial {
            assert_eq!(s.finish().unwrap(), openings);
        }
        combined.check(&terminal, &openings).unwrap();
    }
}

#[test]
fn shared_factor_matches_swapped_operands_squares_and_duplicate_input_gates() {
    let a = Mle::from_evaluations([true, false, false, true].map(F2::from).to_vec()).unwrap();
    let b = Mle::from_evaluations([0, 1 << 63, 1, 3].map(base).to_vec()).unwrap();
    let c = Mle::from_evaluations((0..4).map(|i| q(5, i + 1)).collect()).unwrap();
    let tables = [Table::Bit(&a), Table::Base(&b), Table::Extension(&c)];
    let graph = Circuit::new(
        3,
        vec![
            Input(0),
            Input(1),
            Input(2),
            Input(0),
            Mul(1, 0),
            Mul(3, 2),
            Mul(0, 3),
            Mul(4, 5),
        ],
        7,
    )
    .unwrap();
    let weights = [q(1, 9), q(0, 1), q(5, 1 << 63)];
    compare(
        &graph,
        &[(4, &[1, 0]), (5, &[0, 2]), (6, &[0, 0])],
        &tables,
        &weights,
        &[q(3, 7), q(1, 4)],
    );
    // The original output is quartic and is excluded from both reductions.
    let claims = [(4, Q::ZERO), (5, Q::ZERO), (6, Q::ZERO)];
    let fixed = Batch::new(&graph, 2, &claims).unwrap();
    let factored = fixed.combine_factored(&weights).unwrap();
    assert_eq!(factored.circuit().gates().len(), 13);
    assert_eq!(factored.circuit().gates().last(), Some(&Mul(0, 11)));
}

#[test]
fn disjoint_inputs_and_mixed_degrees_use_the_maximum_selected_bound() {
    let columns: Vec<_> = (0..4)
        .map(|i| Mle::from_evaluations((1..=8).map(|j| base((i + 1) * j)).collect()).unwrap())
        .collect();
    let tables: Vec<_> = columns.iter().map(Table::Base).collect();
    let graph = Circuit::new(
        4,
        vec![
            Input(0),
            Input(1),
            Input(2),
            Input(3),
            Mul(0, 1),
            Mul(3, 2),
            Mul(4, 2),
            Constant(Q::ONE),
        ],
        0,
    )
    .unwrap();
    let point = [q(0, 1), Q::ONE, q(7, 8)];
    compare(
        &graph,
        &[(4, &[0, 1]), (5, &[3, 2])],
        &tables,
        &[q(3, 1), q(4, 5)],
        &point,
    );
    compare(
        &graph,
        &[(7, &[]), (1, &[1]), (6, &[0, 1, 2])],
        &tables,
        &[q(8, 3), Q::ONE, q(0, 1)],
        &point,
    );
    // Duplicate claims can cancel, but the public degree bound remains three.
    compare(
        &graph,
        &[(6, &[0, 1, 2]), (6, &[0, 1, 2])],
        &tables,
        &[Q::ONE; 2],
        &point,
    );
}

#[test]
fn zero_variables_still_require_the_complete_terminal_opening() {
    let a = Mle::from_evaluations(vec![base(5)]).unwrap();
    let b = Mle::from_evaluations(vec![base(8)]).unwrap();
    let tables = [Table::Base(&a), Table::Base(&b)];
    let graph = Circuit::new(2, vec![Input(0), Input(1), Mul(0, 1), Mul(1, 1)], 0).unwrap();
    let weights = [q(0, 1), q(2, 5)];
    compare(
        &graph,
        &[(2, &[0, 1]), (3, &[1, 1])],
        &tables,
        &weights,
        &[],
    );
    let values = values(&tables, &[]);
    let claims = [(2, values[0] * values[1]), (3, values[1].square())];
    let fixed = Batch::new(&graph, 0, &claims).unwrap();
    let combined = fixed.combine_factored(&weights).unwrap();
    let terminal = combined.verifier().unwrap().finish().unwrap();
    assert_eq!(
        combined.check(&terminal, &values[..1]),
        Err(Error::InputCount)
    );
    assert_eq!(
        combined.check(&terminal, &[values[0] + Q::ONE, values[1]]),
        Err(Error::Terminal)
    );
    let wrong = EvaluationClaim {
        point: vec![Q::ONE],
        value: terminal.value,
    };
    assert_eq!(combined.check(&wrong, &values), Err(Error::Dimension));
    let constant = Circuit::new(0, vec![Constant(Q::ONE)], 0).unwrap();
    compare(&constant, &[(0, &[])], &[], &[q(0, 1)], &[]);
    compare(&constant, &[(0, &[])], &[], &[q(0, 1)], &weights);
}

#[test]
fn invalid_batches_fail_before_rounds_and_false_sums_are_detected() {
    let c = Circuit::new(1, vec![Input(0)], 0).unwrap();
    let claims = [(0, Q::ZERO)];
    assert_eq!(Batch::new(&c, 1, &[]).unwrap_err(), Error::InputCount);
    assert_eq!(
        Batch::new(&c, 1, &[(1, Q::ZERO)]).unwrap_err(),
        Error::InvalidGate
    );
    assert_eq!(
        Batch::new(&c, usize::BITS as usize, &claims).unwrap_err(),
        Error::ResourceLimit
    );
    let fixed = Batch::new(&c, 1, &claims).unwrap();
    assert_eq!(fixed.combine(&[]).unwrap_err(), Error::InputCount);
    assert_eq!(
        fixed.combine_factored(&[Q::ONE; 2]).unwrap_err(),
        Error::InputCount
    );
    let combined = fixed.combine(&[q(3, 4)]).unwrap();
    let short = Mle::from_evaluations(vec![Q::ONE]).unwrap();
    assert!(matches!(combined.prover(&[]), Err(Error::InputCount)));
    assert!(matches!(
        combined.prover(&[Table::Extension(&short)]),
        Err(Error::Dimension)
    ));
    let a = Mle::from_evaluations(vec![Q::ONE, Q::ZERO]).unwrap();
    let tables = [Table::Extension(&a)];
    let mut p = combined.prover(&tables).unwrap();
    let mut v = combined.verifier().unwrap();
    assert_eq!(
        v.receive_round(p.round_polynomial().unwrap()),
        Err(Error::Endpoints)
    );
    let many = vec![(0, Q::ONE); 65_536];
    let large = Batch::new(&c, 1, &many).unwrap();
    assert_eq!(
        large.combine(&vec![Q::ONE; many.len()]).unwrap_err(),
        Error::ResourceLimit
    );
}

#[test]
fn shared_output_with_many_repeated_claims_keeps_the_smaller_valid_graph() {
    use kyet_sumcheck::Gate::{Input, Mul};
    let c = Circuit::new(1, vec![Input(0), Mul(0, 0)], 1).unwrap();
    let claims = vec![(1, Q::ONE); 16384];
    let b = Batch::new(&c, 1, &claims).unwrap();
    let combined = b.combine_factored(&vec![Q::ONE; claims.len()]).unwrap();
    assert_eq!(combined.claim(), Q::ZERO);
    assert_eq!(combined.circuit().gates().len(), 2 + 3 * claims.len() - 1);
}
