//! Differential checks for prepared monomial conversion.

use kyet_field::{Binary64, Binary128, BinaryField, Field, Tower8};
use kyet_polynomial::{AdditiveNtt, AdditiveNttError};

fn compare<F: BinaryField>(plan: &AdditiveNtt<F>, input: &[F]) {
    let c = plan.prepare_monomial();
    let mut expected = input.to_vec();
    let mut actual = input.to_vec();
    plan.monomial_to_novel(&mut expected).unwrap();
    c.monomial_to_novel(&mut actual).unwrap();
    assert_eq!(actual, expected);

    // Check an independent monomial evaluation on representative points.
    let mut values = actual.clone();
    plan.forward(&mut values).unwrap();
    for i in [0, plan.size() / 3, plan.size() - 1] {
        let x = plan.point(i).unwrap();
        let horner = input.iter().rev().fold(F::ZERO, |y, &a| y * x + a);
        assert_eq!(values[i], horner);
    }
    c.novel_to_monomial(&mut actual).unwrap();
    assert_eq!(actual, input);
    expected.copy_from_slice(input);
    plan.novel_to_monomial(&mut expected).unwrap();
    c.novel_to_monomial(&mut actual).unwrap();
    assert_eq!(actual, expected);
    c.monomial_to_novel(&mut actual).unwrap();
    assert_eq!(actual, input);
}

#[test]
fn scaled_directions_and_arbitrary_lengths() {
    let word =
        |i: usize| Binary64::from_bits((i as u64).wrapping_mul(0x71ac_253e_d274_38af)).unwrap();
    for m in 0..=12 {
        let mut input = (1..=1 << m).map(word).collect::<Vec<_>>();
        if m > 0 {
            *input.last_mut().unwrap() = Binary64::ZERO;
        }
        let dirs = (0..m)
            .map(|i| Binary64::from_bits(3 << i).unwrap() * word(1))
            .collect::<Vec<_>>();
        compare(&AdditiveNtt::new(&dirs, word(13)).unwrap(), &input);
        compare(
            &AdditiveNtt::<Binary64>::cantor(m, word(7)).unwrap(),
            &input,
        );
    }

    let word = |i: usize| {
        Binary128::from_bits((i as u128).wrapping_mul(0xb7562b54_4ad040d2_abb58b4f_c92cc819))
            .unwrap()
    };
    let input = (1..=1024).map(word).collect::<Vec<_>>();
    let dirs = (0..10)
        .map(|i| Binary128::from_bits(1 << i).unwrap())
        .collect::<Vec<_>>();
    compare(&AdditiveNtt::new(&dirs, Binary128::ZERO).unwrap(), &input);
}

#[test]
fn every_monomial_in_a_small_tower() {
    let x = Tower8::from_bits(27).unwrap();
    let basis = core::array::from_fn::<_, 5, _>(|i| Tower8::from_bits(1 << i).unwrap() * x);
    let plan = AdditiveNtt::new(&basis, Tower8::ONE).unwrap();
    for j in 0..plan.size() {
        let mut input = vec![Tower8::ZERO; plan.size()];
        input[j] = Tower8::ONE;
        compare(&plan, &input);
    }
}

#[test]
fn both_directions_reject_invalid_lengths_without_writes() {
    for plan in [
        AdditiveNtt::<Binary64>::cantor(2, Binary64::ZERO).unwrap(),
        AdditiveNtt::new(
            &[Binary64::ONE, Binary64::from_bits(2).unwrap()],
            Binary64::ONE,
        )
        .unwrap(),
    ] {
        let c = plan.prepare_monomial();
        for n in [0, 3, 5] {
            let input = vec![Binary64::ONE; n];
            let mut work = input.clone();
            let error = AdditiveNttError::LengthMismatch {
                expected: 4,
                actual: n,
            };
            assert_eq!(c.monomial_to_novel(&mut work), Err(error));
            assert_eq!(work, input);
            assert_eq!(c.novel_to_monomial(&mut work), Err(error));
            assert_eq!(work, input);
        }
    }
}
