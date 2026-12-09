use kyet_field::{Binary64, F2, Field, Quadratic128, Tower2 as F4};
use kyet_polynomial::{
    MultilinearCoefficientPolynomial, MultilinearEvaluationPolynomial, MultilinearPoly,
    PointDimensionError, UnivariateCoefficientPolynomial, UnivariateEvaluationError,
    UnivariateEvaluationPolynomial, UnivariatePoly, equality_hypercube, evaluate_equality,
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
fn univariate_conversion_preserves_order_and_actual_degree() {
    let b64 = |bits| Binary64::from_bits(bits).unwrap();
    let (zero, one, x) = (Binary64::ZERO, Binary64::ONE, b64(2));
    let polynomial = UnivariateCoefficientPolynomial::from_coefficients(vec![x, one, zero, one]);
    let points = vec![b64(4), one, zero, x, b64(3)];
    // p(t) = x + t + t³, sampled in the order above.
    let values = vec![b64(0x46), x, x, b64(8), b64(0x0e)];
    let evaluations =
        UnivariateEvaluationPolynomial::from_evaluations(points.clone(), values.clone()).unwrap();
    assert_eq!(
        polynomial.to_evaluations(points.clone()).unwrap(),
        evaluations
    );
    assert_eq!(evaluations.points(), points);
    assert_eq!(evaluations.evaluations(), values);
    assert_eq!(evaluations.degree(), Some(3));
    assert_eq!(evaluations.evaluate(one), x);
    assert_eq!(evaluations.evaluate(b64(8)), b64(0x20a));
    let y = Quadratic128::new(zero, one);
    assert_eq!(evaluations.evaluate_ext(y), Quadratic128::new(zero, b64(4)));
    assert_eq!(evaluations.into_coefficients(), polynomial);
}

#[test]
fn univariate_evaluation_domain_validation_and_zero() {
    let (zero, one) = (F2::ZERO, F2::ONE);
    assert_eq!(
        UnivariateEvaluationPolynomial::from_evaluations(vec![one], vec![]),
        Err(UnivariateEvaluationError::LengthMismatch {
            points: 1,
            evaluations: 0,
        })
    );
    let duplicate = UnivariateEvaluationError::DuplicatePoint {
        first: 0,
        second: 2,
    };
    assert_eq!(
        UnivariateEvaluationPolynomial::from_evaluations(vec![one, zero, one], vec![zero; 3]),
        Err(duplicate)
    );
    let linear = UnivariateCoefficientPolynomial::from_coefficients(vec![zero, one]);
    assert_eq!(linear.to_evaluations(vec![one, zero, one]), Err(duplicate));
    assert_eq!(
        linear.to_evaluations(vec![one]),
        Err(UnivariateEvaluationError::TooFewPoints {
            required: 2,
            actual: 1,
        })
    );
    assert_eq!(
        linear
            .to_evaluations(vec![one, zero])
            .unwrap()
            .into_coefficients(),
        linear
    );

    let zero_polynomial = UnivariateCoefficientPolynomial::from_coefficients(vec![zero]);
    for domain in [vec![], vec![one, zero]] {
        let evaluations = zero_polynomial.to_evaluations(domain).unwrap();
        assert_eq!(evaluations.degree(), None);
        assert_eq!(evaluations.evaluate(zero), zero);
        assert_eq!(evaluations.evaluate_ext(F4::ONE), F4::ZERO);
        assert_eq!(evaluations.into_coefficients(), zero_polynomial);
    }
    let constant = UnivariateEvaluationPolynomial::from_evaluations(vec![zero], vec![one]).unwrap();
    assert_eq!(constant.degree(), Some(0));
    assert_eq!(constant.evaluate(one), one);
    assert_eq!(constant.into_coefficients().coefficients(), &[one]);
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
fn multilinear_coefficient_shape_and_constant() {
    let (zero, one) = (F2::ZERO, F2::ONE);
    assert!(MultilinearCoefficientPolynomial::<F2>::from_coefficients(vec![]).is_none());
    assert!(MultilinearCoefficientPolynomial::from_coefficients(vec![zero; 3]).is_none());

    let constant = MultilinearCoefficientPolynomial::from_coefficients(vec![one]).unwrap();
    assert_eq!(constant.num_vars(), 0);
    assert_eq!(constant.evaluate(&[]), Ok(one));
    assert_eq!(constant.evaluate_ext::<F4>(&[]), Ok(F4::ONE));
    assert_eq!(
        constant.evaluate(&[zero]),
        Err(PointDimensionError {
            expected: 0,
            actual: 1,
        })
    );
    let evaluations = constant.clone().into_evaluations();
    assert_eq!(evaluations.evaluations(), &[one]);
    assert_eq!(evaluations.into_coefficients(), constant);
}

#[test]
fn multilinear_conversion_preserves_monomial_and_cube_order() {
    let b64 = |bits| Binary64::from_bits(bits).unwrap();
    let (zero, one) = (Binary64::ZERO, Binary64::ONE);
    // p(a, b, c) = b + a*c + a*b*c, with a in the low bit.
    let coefficients = vec![zero, zero, one, zero, zero, one, zero, one];
    let polynomial =
        MultilinearCoefficientPolynomial::from_coefficients(coefficients.clone()).unwrap();
    let evaluations = MultilinearEvaluationPolynomial::from_evaluations(vec![
        zero, zero, one, one, zero, one, one, one,
    ])
    .unwrap();
    assert_eq!(polynomial.num_vars(), 3);
    assert_eq!(polynomial.coefficients(), coefficients);
    assert_eq!(
        polynomial.evaluate(&[b64(2), b64(4), b64(8)]),
        Ok(b64(0x54))
    );
    assert_eq!(polynomial.clone().into_evaluations(), evaluations);
    assert_eq!(evaluations.into_coefficients(), polynomial);

    // A coefficient table keeps its declared variables even when they are unused.
    let constant =
        MultilinearCoefficientPolynomial::from_coefficients(vec![one, zero, zero, zero]).unwrap();
    assert_eq!(constant.clone().into_evaluations().evaluations(), &[one; 4]);
    assert_eq!(
        constant.into_evaluations().into_coefficients().num_vars(),
        2
    );
}

#[test]
fn multilinear_conversion_commutes_with_evaluation() {
    let binary = [F2::ZERO, F2::ONE];
    let x = F4::new(F2::ZERO, F2::ONE);
    let extension = [F4::ZERO, F4::ONE, x, F4::ONE + x];

    for num_vars in 0..=3 {
        let cube_len = 1 << num_vars;
        for table_bits in 0usize..(1 << cube_len) {
            let values = (0..cube_len)
                .map(|index| binary[(table_bits >> index) & 1])
                .collect();
            let evaluations = MultilinearEvaluationPolynomial::from_evaluations(values).unwrap();
            let coefficients = evaluations.clone().into_coefficients();

            // The input table itself fixes the expected value at each Boolean point.
            for (index, &value) in evaluations.evaluations().iter().enumerate() {
                let point: Vec<_> = (0..num_vars)
                    .map(|variable| binary[(index >> variable) & 1])
                    .collect();
                assert_eq!(evaluations.evaluate(&point), Ok(value));
                assert_eq!(coefficients.evaluate(&point), Ok(value));
            }

            // Enumerate all extension-field points with one base-four digit per coordinate.
            for point_index in 0usize..(1 << (2 * num_vars)) {
                let point: Vec<_> = (0..num_vars)
                    .map(|variable| extension[(point_index >> (2 * variable)) & 3])
                    .collect();
                assert_eq!(
                    coefficients.evaluate_ext(&point),
                    evaluations.evaluate_ext(&point),
                    "table {table_bits:#b}, point {point:?}"
                );
            }
        }
    }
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
    let coefficients = mle.clone().into_coefficients();
    assert_eq!(
        coefficients.coefficients(),
        &[F2::ONE, F2::ONE, F2::ZERO, F2::ONE]
    );
    assert_eq!(coefficients.evaluate_ext(&[x, F4::ONE + x]), Ok(x));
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
    assert_eq!(
        coefficients.evaluate_ext(&[F4::ONE; 3]),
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
