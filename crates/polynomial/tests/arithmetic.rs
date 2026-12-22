use kyet_field::{Binary64, Field};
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
