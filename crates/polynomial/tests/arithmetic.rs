use kyet_field::{Binary64, F2, Field, Tower2};
use kyet_polynomial::{UnivariateCoefficientPolynomial, UnivariatePoly};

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
    for p in &polynomials {
        for &r in &field {
            let (q, rem) = p.div_by_linear(r);
            assert_eq!(rem, p.evaluate(r));
            let linear = SmallPoly::from_coefficients(vec![-r, Tower2::ONE]);
            assert_eq!(p.div_rem(&linear), Some((q, SmallPoly::constant(rem))));
        }
        for d in &polynomials[..64] {
            let product = p * d;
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
