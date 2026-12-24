use kyet_field::{Binary64, ExtensionField, F2, Field, Quadratic128, Tower2};
use kyet_polynomial::{
    MultilinearArithmeticError, MultilinearCoefficientPolynomial, MultilinearEvaluationPolynomial,
    MultilinearPoly, UnivariateCoefficientPolynomial, UnivariatePoly,
};

type Poly = UnivariateCoefficientPolynomial<Binary64>;

fn binary(bits: u64) -> Binary64 {
    Binary64::from_bits(bits).unwrap()
}

#[test]
fn univariate_arithmetic_preserves_normalization() {
    let zero = Poly::zero();
    let one = Poly::one();
    let x = binary(2);
    let p = Poly::from_coefficients(vec![Binary64::ONE, x, Binary64::ONE]);
    let q = Poly::from_coefficients(vec![x, Binary64::ONE]);
    assert_eq!(Poly::constant(Binary64::ZERO), zero);
    assert_eq!(Poly::constant(Binary64::ONE), one);
    assert_eq!(&zero + &p, p);
    assert_eq!(&p - &p, zero);
    assert_eq!((&p + &p).degree(), None);
    assert_eq!(&p * &one, p);
    assert_eq!(&zero * &q, zero);
    assert_eq!(&q * &zero, zero);
    assert_eq!(p.scale(Binary64::ZERO), zero);
    assert_eq!(p.scale(x).coefficients(), &[x, binary(4), x]);
    assert_eq!(
        (&q + &p).coefficients(),
        &[binary(3), binary(3), Binary64::ONE]
    );
    assert_eq!(&(&p + &q) - &p, q);
    // (1 + xT + T²)(x + T) = x + (1 + x²)T + T³.
    assert_eq!(
        (&p * &q).coefficients(),
        &[x, binary(5), Binary64::ZERO, Binary64::ONE]
    );
}

#[test]
fn division_by_nonmonic_linear_polynomial() {
    // (1 + xT)(x + T²) + 1 = (x + 1) + x²T + T² + xT³.
    let p = Poly::from_coefficients([3, 4, 1, 2].map(binary).to_vec());
    let d = Poly::from_coefficients(vec![Binary64::ONE, binary(2)]);
    let q = Poly::from_coefficients(vec![binary(2), Binary64::ZERO, Binary64::ONE]);
    assert_eq!(p.div_rem(&d), Some((q, Poly::one())));
    assert_eq!(d.div_rem(&p), Some((Poly::zero(), d.clone())));
    assert_eq!(p.div_rem(&Poly::zero()), None);
    assert_eq!(Poly::zero().div_rem(&Poly::zero()), None);
}

/// Expands a cubic times a quadratic directly from their base-four digits.
fn gf4_product_coefficients(lhs: usize, rhs: usize) -> [Tower2; 6] {
    // Digits encode 0, 1, x, x + 1. Addition is XOR and x² = x + 1.
    const MUL: [[u8; 4]; 4] = [[0, 0, 0, 0], [0, 1, 2, 3], [0, 2, 3, 1], [0, 3, 1, 2]];
    let term = |i: usize, j: usize| MUL[(lhs >> (2 * i)) & 3][(rhs >> (2 * j)) & 3];
    [
        term(0, 0),
        term(0, 1) ^ term(1, 0),
        term(0, 2) ^ term(1, 1) ^ term(2, 0),
        term(1, 2) ^ term(2, 1) ^ term(3, 0),
        term(2, 2) ^ term(3, 1),
        term(3, 2),
    ]
    .map(|bits| Tower2::from_bits(bits).unwrap())
}

#[test]
fn exhaustive_small_field_products_and_divisions() {
    type SmallPoly = UnivariateCoefficientPolynomial<Tower2>;
    let x = Tower2::new(F2::ZERO, F2::ONE);
    let field = [Tower2::ZERO, Tower2::ONE, x, x + Tower2::ONE];
    // Four base-four digits enumerate every polynomial of degree at most three.
    let polynomials: Vec<_> = (0..256usize)
        .map(|bits| {
            SmallPoly::from_coefficients((0..4).map(|i| field[(bits >> (2 * i)) & 3]).collect())
        })
        .collect();
    for (p_bits, p) in polynomials.iter().enumerate() {
        for &r in &field {
            let (q, rem) = p.div_by_linear(r);
            assert_eq!(rem, p.evaluate(r));
            let linear = SmallPoly::from_coefficients(vec![-r, Tower2::ONE]);
            assert_eq!(p.div_rem(&linear), Some((q, SmallPoly::constant(rem))));
        }
        for (d_bits, d) in polynomials[..64].iter().enumerate() {
            let product = p * d;
            // Products can have degree five, and T⁴ - T vanishes everywhere in GF(4).
            let expected = gf4_product_coefficients(p_bits, d_bits);
            let len = expected
                .iter()
                .rposition(|&c| c != Tower2::ZERO)
                .map_or(0, |i| i + 1);
            assert_eq!(
                product.coefficients(),
                &expected[..len],
                "p = {p:?}, d = {d:?}"
            );
            assert_eq!(
                product.degree(),
                p.degree().zip(d.degree()).map(|(m, n)| m + n)
            );
            for r in field {
                assert_eq!(product.evaluate(r), p.evaluate(r) * d.evaluate(r));
            }
            if d.degree().is_none() {
                assert_eq!(p.div_rem(d), None);
                continue;
            }
            let (q, rem) = p.div_rem(d).unwrap();
            assert!(rem.degree() < d.degree());
            assert_eq!(&(&q * d) + &rem, *p);
            assert_eq!(product.div_rem(d), Some((p.clone(), SmallPoly::zero())));
        }
    }
}

type Table = MultilinearEvaluationPolynomial<Binary64>;
type Coefficients = MultilinearCoefficientPolynomial<Binary64>;

fn table<const N: usize>(values: [u64; N]) -> Table {
    Table::from_evaluations(values.map(binary).to_vec()).unwrap()
}

#[test]
fn multilinear_constants_keep_the_declared_variables_in_both_bases() {
    let value = binary(7);
    for n in 0..=3 {
        let coefficients = Coefficients::constant(n, value).unwrap();
        let evaluations = Table::constant(n, value).unwrap();
        assert_eq!(coefficients.num_vars(), n);
        assert_eq!(evaluations.num_vars(), n);
        assert_eq!(coefficients.coefficients()[0], value);
        assert_eq!(
            &coefficients.coefficients()[1..],
            vec![Binary64::ZERO; (1 << n) - 1]
        );
        assert_eq!(evaluations.evaluations(), vec![value; 1 << n]);
        let point = vec![binary(2); n];
        assert_eq!(coefficients.evaluate(&point), Ok(value));
        assert_eq!(evaluations.evaluate(&point), Ok(value));
        assert_eq!(coefficients.into_evaluations(), evaluations);

        let zero = Table::zero(n).unwrap();
        let one = Table::one(n).unwrap();
        assert_eq!(Coefficients::zero(n).unwrap().into_evaluations(), zero);
        assert_eq!(Coefficients::one(n).unwrap().into_evaluations(), one);
        assert_eq!(evaluations.checked_add(&zero).unwrap(), evaluations);
        assert_eq!(evaluations.pointwise_mul(&one).unwrap(), evaluations);
    }
}

#[test]
fn multilinear_constructors_reject_impossible_table_sizes() {
    // Cover a length too large in bytes, a shift overflow and a huge variable count.
    let bits = usize::BITS as usize;
    for n in [bits - 1, bits, usize::MAX] {
        assert_eq!(Coefficients::zero(n), None);
        assert_eq!(Coefficients::one(n), None);
        assert_eq!(Coefficients::constant(n, binary(7)), None);
        assert_eq!(Table::zero(n), None);
        assert_eq!(Table::one(n), None);
        assert_eq!(Table::constant(n, binary(7)), None);
    }
}

#[test]
fn multilinear_operations_agree_in_both_bases_and_over_an_extension() {
    let a = table([0, 1, 2, 3]);
    let b = table([2, 2, 1, 1]);
    let ac = a.clone().into_coefficients();
    let bc = b.clone().into_coefficients();
    let sum = a.checked_add(&b).unwrap();
    assert_eq!(sum, table([2, 3, 3, 2]));
    assert_eq!(sum.checked_sub(&b).unwrap(), a);
    assert_eq!(ac.checked_add(&bc).unwrap().into_evaluations(), sum);
    assert_eq!(
        ac.checked_sub(&bc).unwrap().into_evaluations(),
        a.checked_sub(&b).unwrap()
    );

    let (x, y) = (binary(2), binary(3));
    let combination = Table::linear_combination(&[(x, &a), (y, &b)]).unwrap();
    assert_eq!(combination, table([6, 4, 7, 5]));
    assert_eq!(combination, a.scale(x).checked_add(&b.scale(y)).unwrap());
    let coefficients = Coefficients::linear_combination(&[(x, &ac), (y, &bc)]).unwrap();
    assert_eq!(coefficients.into_evaluations(), combination);
    let point = [Quadratic128::new(x, y), Quadratic128::new(y, x)];
    let expected =
        a.evaluate_ext(&point).unwrap().mul_base(x) + b.evaluate_ext(&point).unwrap().mul_base(y);
    assert_eq!(combination.evaluate_ext(&point), Ok(expected));
}

#[test]
fn multilinear_zero_and_constant_results_keep_their_shape() {
    let a = table([2, 3]);
    let zero = table([0, 0]);
    assert_eq!(a.checked_sub(&a).unwrap(), zero);
    assert_eq!(a.scale(Binary64::ZERO), zero);
    let ac = a.into_coefficients();
    assert_eq!(
        ac.checked_sub(&ac).unwrap().coefficients(),
        &[Binary64::ZERO; 2]
    );
    assert_eq!(ac.scale(Binary64::ZERO).num_vars(), 1);
    let c = table([3]);
    assert_eq!(c.pointwise_mul(&c).unwrap(), table([5]));
    assert_eq!(
        Table::linear_combination(&[(binary(2), &c)]).unwrap(),
        table([6])
    );
    assert_eq!(
        Table::linear_combination(&[(binary(2), &c), (binary(3), &c), (binary(1), &c)]).unwrap(),
        table([0])
    );
}

#[test]
fn multilinear_arithmetic_rejects_mismatched_and_missing_operands() {
    let a = table([1, 2, 3, 4]);
    let b = table([1, 2]);
    let mismatch = MultilinearArithmeticError::VariableCountMismatch {
        expected: 2,
        actual: 1,
    };
    assert_eq!(a.checked_add(&b), Err(mismatch));
    assert_eq!(a.checked_sub(&b), Err(mismatch));
    assert_eq!(a.pointwise_mul(&b), Err(mismatch));
    assert_eq!(
        Table::linear_combination(&[]),
        Err(MultilinearArithmeticError::EmptyCombination)
    );
    assert_eq!(
        Table::linear_combination(&[(binary(1), &a), (binary(0), &b)]),
        Err(mismatch)
    );
    let ac = a.into_coefficients();
    let bc = b.into_coefficients();
    assert_eq!(ac.checked_add(&bc), Err(mismatch));
    assert_eq!(ac.checked_sub(&bc), Err(mismatch));
    assert_eq!(
        Coefficients::linear_combination(&[]),
        Err(MultilinearArithmeticError::EmptyCombination)
    );
    assert_eq!(
        Coefficients::linear_combination(&[(binary(1), &ac), (binary(1), &bc)]),
        Err(mismatch)
    );
}

#[test]
fn pointwise_product_agrees_at_vertices_and_can_differ_off_the_cube() {
    let a = table([0, 1, 2, 3]);
    let b = table([2, 2, 1, 1]);
    let product = a.pointwise_mul(&b).unwrap();
    assert_eq!(product, table([0, 2, 2, 3]));
    for i in 0..4 {
        let vertex = [binary(i & 1), binary(i >> 1)];
        assert_eq!(
            product.evaluate(&vertex).unwrap(),
            a.evaluate(&vertex).unwrap() * b.evaluate(&vertex).unwrap()
        );
    }

    let x = table([0, 1]);
    let r = binary(2);
    let square_on_cube = x.pointwise_mul(&x).unwrap();
    assert_eq!(square_on_cube.evaluate(&[r]), Ok(r));
    assert_ne!(
        square_on_cube.evaluate(&[r]).unwrap(),
        x.evaluate(&[r]).unwrap().square()
    );
}

// Binary fields cannot distinguish addition from subtraction. Wrap an
// arkworks prime field to check the signs in the generic Field algorithms.
mod odd_characteristic {
    use super::*;
    use ark_ff::{Fp64, MontBackend, MontConfig};
    use std::ops;

    #[derive(MontConfig)]
    #[modulus = "7"]
    #[generator = "3"]
    struct Config;
    type Prime = Fp64<MontBackend<Config, 1>>;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    struct F7(Prime);

    macro_rules! delegate {
        ($op:ident, $method:ident, $assign:ident, $assign_method:ident) => {
            impl ops::$op for F7 {
                type Output = Self;
                fn $method(self, rhs: Self) -> Self {
                    Self(self.0.$method(rhs.0))
                }
            }
            impl ops::$assign for F7 {
                fn $assign_method(&mut self, rhs: Self) {
                    self.0.$assign_method(rhs.0);
                }
            }
        };
    }

    delegate!(Add, add, AddAssign, add_assign);
    delegate!(Sub, sub, SubAssign, sub_assign);
    delegate!(Mul, mul, MulAssign, mul_assign);
    delegate!(Div, div, DivAssign, div_assign);

    impl ops::Neg for F7 {
        type Output = Self;
        fn neg(self) -> Self {
            Self(-self.0)
        }
    }

    impl Field for F7 {
        const ZERO: Self = Self(<Prime as ark_ff::AdditiveGroup>::ZERO);
        const ONE: Self = Self(<Prime as ark_ff::Field>::ONE);
        fn try_inverse(self) -> Option<Self> {
            ark_ff::Field::inverse(&self.0).map(Self)
        }
    }

    #[test]
    fn subtraction_and_division_keep_their_signs() {
        let [zero, one, two, three, four, five, six] =
            [0u64, 1, 2, 3, 4, 5, 6].map(|i| F7(i.into()));
        let poly = UnivariateCoefficientPolynomial::from_coefficients;
        // X² + 3X + 4 = (X - 2)(X + 5) + 0 in F₇.
        let p = poly(vec![four, three, one]);
        let d = poly(vec![five, one]);
        assert_eq!(&d - &p, poly(vec![one, five, six]));
        assert_eq!(p.div_by_linear(two), (d.clone(), zero));
        assert_eq!(p.div_rem(&d), Some((d, poly(vec![]))));
        let a = MultilinearEvaluationPolynomial::from_evaluations(vec![one, two]).unwrap();
        let b = MultilinearEvaluationPolynomial::from_evaluations(vec![two, five]).unwrap();
        assert_eq!(a.checked_sub(&b).unwrap().evaluations(), &[six, four]);
        assert_eq!(a.checked_add(&b).unwrap().evaluations(), &[three, zero]);
    }
}
