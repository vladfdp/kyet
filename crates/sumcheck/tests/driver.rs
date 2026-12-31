//! Local protocol sequencing and the independent final-opening boundary.

use core::cell::Cell;
use kyet_field::{Binary64 as B, Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{Circuit, Delivery, Error, Gate, Table, run_interactive};

const O: Q = Q::ONE;
const Z: Q = Q::ZERO;
const Y: Q = Q::new(B::ZERO, B::ONE);
const MODES: [Delivery; 2] = [Delivery::Full, Delivery::Compressed];

#[test]
fn adapter_observes_only_delivered_elements_then_opens_the_point() {
    // A = x₀ x₁. The circuit A² + A vanishes on the cube.
    let a = Mle::from_evaluations(vec![Z, Z, Z, O]).unwrap();
    let c = Circuit::from_products(1, &[(O, &[0, 0]), (O, &[0])]).unwrap();
    for mode in MODES {
        let calls = Cell::new(0);
        let point = run_interactive(
            &c,
            2,
            &[Table::Extension(&a)],
            Z,
            mode,
            |i, elements| {
                assert_eq!(i, calls.get());
                let prefix = [O, Y][i];
                match mode {
                    Delivery::Full => assert_eq!(elements, [Z, prefix, prefix.square()]),
                    Delivery::Compressed => assert_eq!(elements, [Z, prefix.square()]),
                }
                calls.set(i + 1);
                Ok::<_, Error>([Y, Y + O][i])
            },
            |r| {
                assert_eq!(calls.get(), 2);
                assert_eq!(r, [Y, Y + O]);
                calls.set(3);
                Ok([r[0] * r[1]])
            },
        )
        .unwrap();
        assert_eq!(point, [Y, Y + O]);
        assert_eq!(calls.get(), 3);
    }
}

#[test]
fn no_sampling_after_rejection_or_for_zero_variables() {
    let c = Circuit::new(0, vec![Gate::Constant(Y)], 0).unwrap();
    for mode in MODES {
        let point = run_interactive(
            &c,
            0,
            &[],
            Y,
            mode,
            |_, _| panic!("no rounds"),
            |point| {
                assert!(point.is_empty());
                Ok::<_, Error>([])
            },
        )
        .unwrap();
        assert!(point.is_empty());
        let rejected = run_interactive(
            &c,
            1,
            &[],
            Y,
            mode,
            |_, _| panic!("the constant round cannot have nonzero sum"),
            |_| -> Result<Vec<Q>, Error> { panic!("no openings on rejection") },
        );
        assert_eq!(rejected, Err(Error::Endpoints));
        let bad = run_interactive(
            &c,
            0,
            &[],
            O,
            mode,
            |_, _| panic!("no rounds"),
            |_| Ok::<_, Error>([]),
        );
        assert_eq!(bad, Err(Error::Terminal));
    }
}

#[test]
fn empty_polynomial_and_unused_input_still_require_the_exact_openings() {
    let a = Mle::from_evaluations(vec![Z, O]).unwrap();
    let c = Circuit::new(1, vec![Gate::Constant(Z)], 0).unwrap();
    for mode in MODES {
        for (supplied, result) in [
            (vec![], Err(Error::InputCount)),
            (vec![Z], Err(Error::Terminal)),
            (vec![Y], Ok(vec![Y])),
        ] {
            let actual = run_interactive(
                &c,
                1,
                &[Table::Extension(&a)],
                Z,
                mode,
                |_, message| {
                    match mode {
                        Delivery::Full => assert!(message.is_empty()),
                        Delivery::Compressed => assert_eq!(message, [Z]),
                    }
                    Ok::<_, Error>(Y)
                },
                |_| Ok(supplied),
            );
            assert_eq!(actual, result);
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Failure {
    Protocol(Error),
    Sampling,
    Opening,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::Protocol(error)
    }
}

#[test]
fn adapter_failures_stop_without_retry() {
    let a = Mle::from_evaluations(vec![Z, Z, Z, O]).unwrap();
    let c = Circuit::from_products(1, &[(O, &[0])]).unwrap();
    let tables = [Table::Extension(&a)];
    for mode in MODES {
        let mut calls = 0;
        let failure = run_interactive(
            &c,
            2,
            &tables,
            O,
            mode,
            |_, _| {
                calls += 1;
                Err(Failure::Sampling)
            },
            |_| -> Result<Vec<Q>, Failure> { panic!("sampling failed") },
        );
        assert_eq!(failure, Err(Failure::Sampling));
        assert_eq!(calls, 1);
        let failure = run_interactive(
            &c,
            2,
            &tables,
            O,
            mode,
            |_, _| Ok(Y),
            |_| Err::<[Q; 1], _>(Failure::Opening),
        );
        assert_eq!(failure, Err(Failure::Opening));
        let failure = run_interactive(
            &c,
            1,
            &tables,
            O,
            mode,
            |_, _| panic!("wrong dimensions"),
            |_| Ok::<_, Failure>([O]),
        );
        assert_eq!(failure, Err(Failure::Protocol(Error::Dimension)));
    }
}

#[test]
fn false_claim_is_rejected_before_hiding_the_linear_term() {
    let a = Mle::from_evaluations(vec![Z, O]).unwrap();
    let c = Circuit::new(1, vec![Gate::Input(0)], 0).unwrap();
    for mode in MODES {
        let run = |sum| {
            run_interactive(
                &c,
                1,
                &[Table::Extension(&a)],
                sum,
                mode,
                |_, _| {
                    assert_eq!(sum, O);
                    Ok::<_, Error>(Z)
                },
                |r| Ok([r[0]]),
            )
        };
        assert_eq!(run(Z), Err(Error::Endpoints));
        assert_eq!(run(O), Ok(vec![Z]));
    }
}

#[test]
fn local_prover_does_not_reconstruct_products_from_a_false_public_sum() {
    let a = Mle::from_evaluations(vec![Z, O]).unwrap();
    let t = [Table::Extension(&a); 2];
    // A literal addition changes the root gate, even for an offset of zero.
    for c in [
        Circuit::from_products(2, &[(O, &[0, 1])]).unwrap(),
        Circuit::from_products(2, &[(O, &[0, 1]), (Y, &[])]).unwrap(),
    ] {
        for mode in MODES {
            let run = |sum| {
                run_interactive(
                    &c,
                    1,
                    &t,
                    sum,
                    mode,
                    |_, _| {
                        assert_eq!(sum, O);
                        Ok::<_, Error>(Z)
                    },
                    |r| {
                        assert_eq!(sum, O);
                        Ok([r[0]; 2])
                    },
                )
            };
            assert_eq!(run(Z), Err(Error::Endpoints));
            assert_eq!(run(O), Ok(vec![Z]));
        }
    }
}
