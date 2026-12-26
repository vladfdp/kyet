//! Check a fixed-width field-element message independently of the prover.

use kyet_field::{Field, Tower2 as F};
use kyet_polynomial::UnivariatePoly;
use kyet_sumcheck::{
    Circuit, CompressedRound as Message, Error, Gate::*, RoundPolynomial as Poly, Verifier,
};

const Z: F = F::ZERO;
const O: F = F::ONE;

#[test]
fn exhaustive_coefficients_and_padding_through_degree_five() {
    // Enumerate all coefficient vectors, including leading cancellation and zero.
    for d in 0..=5 {
        for code in 0..4usize.pow(d + 1) {
            let coefficients: Vec<_> = (0..=d)
                .map(|i| F::from_bits(((code >> (2 * i)) & 3) as u8).unwrap())
                .collect();
            let expected: Vec<_> = coefficients
                .iter()
                .enumerate()
                .filter_map(|(i, &x)| (i != 1).then_some(x))
                .collect();
            let g = Poly::from_coefficients(coefficients);
            let sum = g.evaluate(Z) + g.evaluate(O);
            let encoded = Message::encode(&g, d as usize).unwrap();
            assert_eq!(encoded.elements(), expected);
            let received = Message::from_elements(expected);
            assert_eq!(received.decode(d as usize, sum).unwrap(), g);
        }
    }
}

#[test]
fn agreed_width_and_degree_are_mandatory() {
    for d in [1025, usize::MAX] {
        assert_eq!(
            Message::encode(&Poly::<F>::zero(), d),
            Err(Error::ResourceLimit)
        );
        let short = Message::from_elements(vec![Z]);
        assert_eq!(short.decode(d, Z), Err(Error::ResourceLimit));
    }
    for d in [0usize, 1, 2, 3, 5, 1024] {
        let width = d.max(1);
        for size in [width - 1, width + 1] {
            let malformed = Message::from_elements(vec![Z; size]);
            assert_eq!(malformed.decode(d, Z), Err(Error::Width));
        }
        let mut too_high = vec![Z; d + 2];
        too_high[d + 1] = O;
        assert_eq!(
            Message::encode(&Poly::from_coefficients(too_high), d),
            Err(Error::Degree)
        );
        let zero = Message::encode(&Poly::<F>::zero(), d).unwrap();
        assert_eq!(zero.elements(), vec![Z; width]);
        assert_eq!(zero.decode(d, Z).unwrap(), Poly::zero());
    }
}

#[test]
fn constant_and_linear_messages_keep_the_constant() {
    let t = F::from_bits(2).unwrap();
    let c = Circuit::new(0, vec![Constant(t)], 0).unwrap();
    let send = || Message::from_elements(vec![t]);
    let mut invalid = Verifier::new(&c, 1, O).unwrap();
    assert_eq!(invalid.receive_compressed(send()), Err(Error::Endpoints));
    assert!(invalid.bind(t).is_err());
    let mut valid = Verifier::new(&c, 1, Z).unwrap();
    valid.receive_compressed(send()).unwrap();
    valid.bind(t).unwrap();
    valid.finish().unwrap().check(&c, &[]).unwrap();

    let line = Circuit::new(1, vec![Input(0)], 0).unwrap();
    let mut v = Verifier::new(&line, 1, O).unwrap();
    v.receive_compressed(send()).unwrap();
    v.bind(O).unwrap();
    v.finish().unwrap().check(&line, &[t + O]).unwrap();

    // The same c₀ with the false sum zero reconstructs a constant. The
    // independent value of the public input A(X) = t + X detects the error.
    let mut wrong = Verifier::new(&line, 1, Z).unwrap();
    wrong.receive_compressed(send()).unwrap();
    wrong.bind(t).unwrap();
    assert_eq!(
        wrong.finish().unwrap().check(&line, &[Z]),
        Err(Error::Terminal)
    );
}

#[test]
fn malformed_messages_preserve_state_and_tampering_reaches_the_final_check() {
    // H(X) = X + X² vanishes at both endpoints. At t, t + t² = 1.
    let c = Circuit::new(1, vec![Input(0), Mul(0, 0), Add(0, 1)], 2).unwrap();
    let t = F::from_bits(2).unwrap();
    for (elements, honest) in [([Z, O], true), ([O, O], false), ([Z, Z], false)] {
        let mut v = Verifier::new(&c, 1, Z).unwrap();
        let send = || Message::from_elements(elements.to_vec());
        assert!(
            v.receive_compressed(Message::from_elements(vec![Z]))
                .is_err()
        );
        assert!(v.bind(t).is_err());
        v.receive_compressed(send()).unwrap();
        assert!(v.receive_round(Poly::zero()).is_err());
        assert!(v.receive_compressed(send()).is_err());
        v.bind(t).unwrap();
        assert!(v.receive_compressed(send()).is_err());
        let claim = v.finish().unwrap();
        assert_eq!(claim.check(&c, &[t]).is_ok(), honest);
    }
}
