//! Check when the prover is allowed to use the supplied endpoint sum.

use kyet_field::{Binary64 as B, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};
use kyet_sumcheck::{Circuit, Error, Gate::*, Options, ProductKernel::*, Prover, Table, Verifier};

const Z: Q = Q::ZERO;
const O: Q = Q::ONE;
const Y: Q = Q::new(B::ZERO, B::ONE);

// For A=x₀x₁, both honest messages for A^d are monomials.
fn check_power(c: &Circuit<Q>, options: Options) {
    let a = Mle::from_evaluations(vec![Z, Z, Z, O]).unwrap();
    let tables = [Table::Extension(&a)];
    let d = c.degree_bound();
    for claim in [None, Some(O)] {
        let mut p = Prover::with_options(c, 2, &tables, options, claim).unwrap();
        let mut v = Verifier::new(c, 2, O).unwrap();
        for r in [Y, Y + O] {
            let g = p.round_polynomial().unwrap();
            let mut expected = vec![Z; d + 1];
            expected[d] = v.claim();
            assert_eq!(g.coefficients(), expected);
            v.receive_round(g).unwrap();
            p.bind(r).unwrap();
            v.bind(r).unwrap();
        }
        let values = [Y * (Y + O)];
        assert_eq!(p.finish().unwrap(), values);
        v.finish().unwrap().check(c, &values).unwrap();
    }
}

// A false hint distinguishes reconstruction from a full fallback, which
// computes the honest message and fails the incorrect endpoint requirement.
fn false_sum(c: &Circuit<Q>, options: Options, reconstructs: bool) {
    let a = Mle::from_evaluations(vec![Z, O]).unwrap();
    let tables = [Table::Extension(&a)];
    let sum = c.evaluate(&[Z]).unwrap() + c.evaluate(&[O]).unwrap() + O;
    let mut p = Prover::with_options(c, 1, &tables, options, Some(sum)).unwrap();
    let mut v = Verifier::new(c, 1, sum).unwrap();
    let g = p.round_polynomial().unwrap();
    assert_eq!(g.evaluate(Z) + g.evaluate(O) == sum, reconstructs);
    if reconstructs {
        v.receive_round(g).unwrap();
        v.bind(Y).unwrap();
        p.bind(Y).unwrap();
        assert_eq!(p.finish().unwrap(), [Y]);
        assert_eq!(v.finish().unwrap().check(c, &[Y]), Err(Error::Terminal));
    } else {
        let full = Prover::reference(c, 1, &tables)
            .unwrap()
            .round_polynomial()
            .unwrap();
        assert_eq!(g, full);
        assert_eq!(v.receive_round(g), Err(Error::Endpoints));
    }
}

#[test]
fn quadratic_claim_is_confined_to_the_root() {
    // The designated output need not be the last gate.
    let square = Circuit::new(1, vec![Input(0), Mul(0, 0), Mul(1, 0)], 1).unwrap();
    let scaled = Circuit::new(1, vec![Input(0), Mul(0, 0), Constant(Y), Mul(1, 2)], 3).unwrap();
    for product in [Schoolbook, QuadraticThree, QuadraticClaim] {
        let options = Options {
            product,
            ..Default::default()
        };
        check_power(&square, options);
        false_sum(&square, options, product == QuadraticClaim);
        false_sum(&scaled, options, false);
    }
    let prune = Options {
        prune: true,
        ..Default::default()
    };
    check_power(&square, prune);
    false_sum(&scaled, prune, true);
}

#[test]
fn cubic_reconstruction_and_degree_fallbacks() {
    let cube = Circuit::new(1, vec![Input(0), Mul(0, 0), Mul(0, 1)], 2).unwrap();
    let shared = Circuit::new(1, vec![Input(0), Mul(0, 0), Mul(1, 0), Add(1, 2)], 3).unwrap();
    for product in [QuadraticClaim, CubicClaim, CubicAlpha, Interpolate] {
        let options = Options {
            product,
            ..Default::default()
        };
        check_power(&cube, options);
        false_sum(&cube, options, matches!(product, CubicClaim | CubicAlpha));
        false_sum(&shared, options, false);
    }
    let options = Options {
        product: Interpolate,
        ..Default::default()
    };
    let excess = Circuit::from_products(1, &[(O, &[0; 17])]).unwrap();
    check_power(&excess, options);
    false_sum(&excess, options, false);
}
