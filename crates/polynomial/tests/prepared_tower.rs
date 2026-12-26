//! Short unshifted Cantor domains in native tower coordinates.

use kyet_field::{Binary64, Binary128, BinaryField, Field, Tower64, Tower128};
use kyet_polynomial::{AdditiveNtt, AdditiveNttError};

macro_rules! check {
    ($name:ident,$binary:ty,$tower:ty) => {
        #[test]
        fn $name() {
            for m in 0..=9 {
                let base = AdditiveNtt::<$binary>::cantor(m, <$binary>::ZERO).unwrap();
                let plan = base.prepare_tower_bytes().unwrap();
                let n = 1 << m;
                assert_eq!(plan.size(), n);
                let mut scratch = vec![<$binary>::ZERO; n];

                // Every basis position, varying the bit and byte of the
                // coefficient so that all word lanes are exercised.
                for j in 0..n {
                    let mut input = vec![<$tower>::ZERO; n];
                    input[j] = <$tower>::from_bits(1 << (j % <$tower>::DEGREE)).unwrap();
                    let mut expected = input.clone();
                    base.forward_tower(&mut expected, &mut scratch).unwrap();
                    let mut actual = input.clone();
                    plan.forward(&mut actual).unwrap();
                    assert_eq!(actual, expected);
                    plan.inverse(&mut actual).unwrap();
                    assert_eq!(actual, input);
                }

                // Both directions on arbitrary dense full-width words.
                let mut state = 0x65ab_3814_8a85_b845_412e_d3f0_c6bf_b031_u128;
                let input = (0..n)
                    .map(|i| {
                        state ^= state << 13;
                        state ^= state >> 7;
                        state ^= state << 17;
                        let bits = match i {
                            0 => u128::MAX,
                            1 => 0,
                            _ => state,
                        };
                        <$tower>::from_bits(bits as _).unwrap()
                    })
                    .collect::<Vec<_>>();
                let mut actual = input.clone();
                let mut expected = input.clone();
                plan.forward(&mut actual).unwrap();
                base.forward_tower(&mut expected, &mut scratch).unwrap();
                assert_eq!(actual, expected);
                let mut actual = input.clone();
                let mut expected = input;
                plan.inverse(&mut actual).unwrap();
                base.inverse_tower(&mut expected, &mut scratch).unwrap();
                assert_eq!(actual, expected);

                // On an unshifted Cantor domain the first normalized
                // factor is X, so this verifies point order directly.
                if n > 1 {
                    let mut linear = vec![<$tower>::ZERO; n];
                    linear[1] = <$tower>::ONE;
                    plan.forward(&mut linear).unwrap();
                    for (i, &value) in linear.iter().enumerate() {
                        assert_eq!(value, base.point(i).unwrap().to_tower());
                    }
                }
                for len in [n - 1, n + 1] {
                    let mut wrong = vec![<$tower>::ONE; len];
                    let error = AdditiveNttError::LengthMismatch {
                        expected: n,
                        actual: len,
                    };
                    assert_eq!(plan.forward(&mut wrong), Err(error));
                    assert_eq!(plan.inverse(&mut wrong), Err(error));
                    assert!(wrong.iter().all(|&x| x == <$tower>::ONE));
                }

                let shifted = AdditiveNtt::<$binary>::cantor(m, <$binary>::ONE).unwrap();
                assert!(shifted.prepare_tower_bytes().is_none());
            }
            let large = AdditiveNtt::<$binary>::cantor(10, <$binary>::ZERO).unwrap();
            assert!(large.prepare_tower_bytes().is_none());
            let mut basis = <$binary>::CANTOR_BASIS[..8].to_vec();
            basis.swap(2, 3);
            let custom = AdditiveNtt::new(&basis, <$binary>::ZERO).unwrap();
            assert!(custom.prepare_tower_bytes().is_none());
        }
    };
}

check!(prepared64, Binary64, Tower64);
check!(prepared128, Binary128, Tower128);
