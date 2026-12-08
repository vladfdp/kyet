use kyet_field::{Binary64, F2, Field, Quadratic128, Tower2 as F4};
use kyet_polynomial::{
    MultilinearEvaluationPolynomial, MultilinearPoly, PointDimensionError,
    UnivariateCoefficientPolynomial, UnivariatePoly, equality_hypercube, evaluate_equality,
};

#[test]
fn univariate_normalization_and_evaluation() {
    let zero = UnivariateCoefficientPolynomial::from_coefficients(vec![F2::ZERO, F2::ZERO]);
    assert!(zero.coefficients().is_empty());
    assert_eq!(zero.degree(), None);
    assert_eq!(zero.evaluate(F2::ONE), F2::ZERO);
    assert_eq!(zero.evaluate_ext(F4::ONE), F4::ZERO);

    let b64 = |bits| Binary64::from_bits(bits).unwrap();
    let x = b64(2);
    let y = Quadratic128::new(Binary64::ZERO, Binary64::ONE);
    // p(t) = x + t + t³. Normalization keeps the zero at degree two.
    let polynomial = UnivariateCoefficientPolynomial::from_coefficients(vec![
        x,
        Binary64::ONE,
        Binary64::ZERO,
        Binary64::ONE,
        Binary64::ZERO,
    ]);
    assert_eq!(
        polynomial.coefficients(),
        &[x, Binary64::ONE, Binary64::ZERO, Binary64::ONE]
    );
    assert_eq!(polynomial.degree(), Some(3));
    assert_eq!(polynomial.evaluate(Binary64::ZERO), x);
    assert_eq!(polynomial.evaluate(x), b64(8));
    // y² = 1 + x*y gives y³ = x + (1 + x²)*y, so p(y) = x²*y.
    assert_eq!(
        polynomial.evaluate_ext(y),
        Quadratic128::new(Binary64::ZERO, b64(4))
    );
}

#[test]
fn multilinear_shape_and_constant() {
    assert!(MultilinearEvaluationPolynomial::<F2>::from_evaluations(vec![]).is_none());
    assert!(MultilinearEvaluationPolynomial::from_evaluations(vec![F2::ZERO; 3]).is_none());

    let mut constant = MultilinearEvaluationPolynomial::from_evaluations(vec![F2::ONE]).unwrap();
    assert_eq!(constant.num_vars(), 0);
    assert_eq!(constant.evaluate(&[]), Ok(F2::ONE));
    assert_eq!(constant.evaluate_ext::<F4>(&[]), Ok(F4::ONE));
    assert_eq!(
        constant.evaluate(&[F2::ZERO]),
        Err(PointDimensionError {
            expected: 0,
            actual: 1,
        })
    );
    assert_eq!(constant.fold(F2::ONE), None);
    assert_eq!(constant.fold_in_place(F2::ONE), None);
    assert_eq!(constant.fold_ext(F4::ONE), None);
    assert_eq!(constant.evaluations(), &[F2::ONE]);
}

#[test]
fn multilinear_adjacent_pairs_and_mixed_evaluation() {
    let mle = MultilinearEvaluationPolynomial::from_evaluations(vec![
        F2::ONE,
        F2::ZERO,
        F2::ONE,
        F2::ONE,
    ])
    .unwrap();
    let x = F4::new(F2::ZERO, F2::ONE);

    assert_eq!(mle.num_vars(), 2);
    assert_eq!(mle.evaluate(&[F2::ONE, F2::ZERO]), Ok(F2::ZERO));
    assert_eq!(mle.evaluate(&[F2::ZERO, F2::ONE]), Ok(F2::ONE));
    assert_eq!(mle.sum_over_hypercube(), F2::ONE);

    let folded = mle.fold(F2::ONE).unwrap();
    assert_eq!(folded.evaluations(), &[F2::ZERO, F2::ONE]);
    let mut in_place = mle.clone();
    assert_eq!(in_place.fold_in_place(F2::ONE), Some(()));
    assert_eq!(in_place, folded);

    let mixed = mle.fold_ext(x).unwrap();
    assert_eq!(mixed.evaluations(), &[F4::ONE + x, F4::ONE]);
    // The table represents 1 + a + a*b, and x*(1 + x) = 1.
    assert_eq!(mle.evaluate_ext(&[x, F4::ONE + x]), Ok(x));
    assert_eq!(
        mle.evaluate(&[F2::ONE]),
        Err(PointDimensionError {
            expected: 2,
            actual: 1,
        })
    );
    assert_eq!(
        mle.evaluate_ext(&[F4::ONE; 3]),
        Err(PointDimensionError {
            expected: 2,
            actual: 3,
        })
    );
}

#[test]
fn multilinear_off_cube_evaluation_matches_successive_folds() {
    let b64 = |bits| Binary64::from_bits(bits).unwrap();
    let (zero, one) = (Binary64::ZERO, Binary64::ONE);
    let (x, x_squared, x_cubed) = (b64(2), b64(4), b64(8));
    // Values of p(a, b, c) = b + a*c + a*b*c, with a in the low bit.
    let mle = MultilinearEvaluationPolynomial::from_evaluations(vec![
        zero, zero, one, one, zero, one, one, one,
    ])
    .unwrap();

    let after_a = [zero, one, x, one];
    let after_b = [x_squared, b64(0x0e)];
    // p(x, x², x³) = x² + x⁴ + x⁶ in the polynomial basis.
    let expected = b64(0x54);
    assert_eq!(mle.evaluate(&[x, x_squared, x_cubed]), Ok(expected));
    assert_eq!(mle.fold(x).unwrap().evaluations(), &after_a);

    let mut in_place = mle;
    assert_eq!(in_place.fold_in_place(x), Some(()));
    assert_eq!(in_place.evaluations(), &after_a);
    assert_eq!(in_place.fold_in_place(x_squared), Some(()));
    assert_eq!(in_place.evaluations(), &after_b);
    assert_eq!(in_place.fold_in_place(x_cubed), Some(()));
    assert_eq!(in_place.evaluations(), &[expected]);
}

#[test]
fn equality_hypercube_matches_bit_order() {
    let x = F4::new(F2::ZERO, F2::ONE);
    let x_plus_one = F4::new(F2::ONE, F2::ONE);
    let point = [x, x_plus_one];
    let evaluations = equality_hypercube(&point).unwrap();

    // The factors use x² = x + 1 and x*(x + 1) = 1.
    assert_eq!(evaluations, [F4::ONE, x_plus_one, x, F4::ONE]);
    for (index, &weight) in evaluations.iter().enumerate() {
        let bit = |i: usize| {
            if index & (1 << i) == 0 {
                F4::ZERO
            } else {
                F4::ONE
            }
        };
        assert_eq!(evaluate_equality(&point, &[bit(0), bit(1)]), Ok(weight));
    }
    // At (x, 0), the coordinate factors are 1 and x.
    assert_eq!(evaluate_equality(&point, &[x, F4::ZERO]), Ok(x));

    assert_eq!(evaluate_equality::<F2>(&[], &[]), Ok(F2::ONE));
    assert_eq!(equality_hypercube::<F2>(&[]), Some(vec![F2::ONE]));
    // This length fits in usize but exceeds the vector's byte limit.
    assert_eq!(
        equality_hypercube(&[F2::ZERO; usize::BITS as usize - 1]),
        None
    );
    assert_eq!(equality_hypercube(&[F2::ZERO; usize::BITS as usize]), None);
    assert_eq!(
        evaluate_equality(&point, &[]),
        Err(PointDimensionError {
            expected: 2,
            actual: 0,
        })
    );
}

#[test]
fn multilinear_folds_binary64_at_a_quadratic128_challenge() {
    let x = Binary64::from_bits(2).unwrap();
    let y = Quadratic128::new(Binary64::ZERO, Binary64::ONE);
    let mle =
        MultilinearEvaluationPolynomial::from_evaluations(vec![Binary64::ONE, Binary64::ONE + x])
            .unwrap();

    // The fold is 1 + x*y, which equals y^2 under leanVM's defining polynomial.
    let expected = Quadratic128::new(Binary64::ONE, x);
    assert_eq!(mle.fold_ext(y).unwrap().evaluations(), &[expected]);
    assert_eq!(mle.evaluate_ext(&[y]), Ok(expected));
    assert_eq!(y.square(), expected);
}
