//! Independent column-by-column butterfly checks, including SIMD tails.

use kyet_field::{Binary64, Binary128, Field, Radix4Field};

macro_rules! check {
    ($name:ident,$f:ty) => {
        #[test]
        fn $name() {
            type F = $f;
            let mut rng = 0x1437_9005_e9ac_fc58_0123_4567_89ab_cdefu128;
            let mut word = || {
                rng ^= rng >> 14;
                rng ^= rng << 19;
                rng ^= rng >> 9;
                F::from_bits(rng as _).unwrap()
            };
            for count in [1, 2, 3, 4, 8] {
                for h in [0, 1, 2, 3, 4, 8, 16, 17, 18, 32, 64] {
                    let mut maps = (0..count).map(|_| [word(), word()]).collect::<Vec<_>>();
                    maps[0] = [F::ZERO; 2];
                    let delta = word();
                    let input = (0..count * h * 4).map(|_| word()).collect::<Vec<_>>();
                    let mut expected = input.clone();
                    for (i, &[t, l]) in maps.iter().enumerate() {
                        for j in i * 4 * h..i * 4 * h + h {
                            let a = input[j] + t * input[j + 2 * h];
                            let b = input[j + h] + t * input[j + 3 * h];
                            let c = a + input[j + 2 * h];
                            let d = b + input[j + 3 * h];
                            expected[j] = a + l * b;
                            expected[j + h] = expected[j] + b;
                            expected[j + 2 * h] = c + (l + delta) * d;
                            expected[j + 3 * h] = expected[j + 2 * h] + d;
                        }
                    }
                    let mut data = input.clone();
                    F::radix4_forward(&mut data, &maps, delta);
                    assert_eq!(data, expected);
                    F::radix4_inverse(&mut data, &maps, delta);
                    assert_eq!(data, input);
                }
            }
        }
    };
}
check!(radix4_64, Binary64);
check!(radix4_128, Binary128);

#[test]
#[should_panic]
fn needs_factors() {
    Binary64::radix4_forward(&mut [], &[], Binary64::ZERO);
}

#[test]
#[should_panic]
fn needs_whole_blocks() {
    Binary128::radix4_inverse(
        &mut [Binary128::ONE; 12],
        &[[Binary128::ONE; 2]; 2],
        Binary128::ONE,
    );
}

macro_rules! check_stripes {
    ($name:ident,$f:ty) => {
        #[test]
        fn $name() {
            type F = $f;
            let make = |i: usize| {
                F::from_bits(
                    (i as u128).wrapping_mul(0xd735_c42d_b4b8_39ac_0dd7_2489_914c_7edf) as _,
                )
                .unwrap()
            };
            let delta = make(29);
            for h in [0, 1, 2, 3, 7, 8, 257, 512] {
                let mut data = (0..4 * h).map(make).collect::<Vec<_>>();
                let source = data.clone();
                for factors in [[F::ZERO; 2], [make(3), make(5)]] {
                    let mut expected = data.clone();
                    F::radix4_forward(&mut expected, &[factors], delta);
                    for inverse in [false, true] {
                        let (lo, hi) = data.split_at_mut(2 * h);
                        let (a, b) = lo.split_at_mut(h);
                        let (c, d) = hi.split_at_mut(h);
                        if inverse {
                            F::radix4_inverse_columns([a, b, c, d], factors, delta);
                            assert_eq!(data, source);
                        } else {
                            F::radix4_forward_columns([a, b, c, d], factors, delta);
                            assert_eq!(data, expected);
                        }
                    }
                }
            }
        }
    };
}
check_stripes!(columns_64, Binary64);
check_stripes!(columns_128, Binary128);

#[test]
fn columns_check_lengths_before_writing() {
    type F = Binary64;
    let mut a = [F::ONE; 3];
    let mut b = [F::ONE; 3];
    let mut c = [F::ZERO; 2];
    let mut d = [F::ONE; 3];
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        F::radix4_forward_columns([&mut a, &mut b, &mut c, &mut d], [F::ONE; 2], F::ONE);
    }));
    assert!(result.is_err());
    assert_eq!([a, b, d], [[F::ONE; 3]; 3]);
    assert_eq!(c, [F::ZERO; 2]);
}

macro_rules! check_translations {
    ($name:ident,$f:ty) => {
        #[test]
        fn $name() {
            type F = $f;
            let make = |i: usize| {
                F::from_bits(
                    (i as u128).wrapping_mul(0x74dc_ec33_9157_4984_5d07_72cc_91d1_3669) as _,
                )
                .unwrap()
            };
            let delta = make(77);
            for count in [1, 2, 7, 16, 128] {
                let offset = [make(5), make(7)];
                let pairs = (0..count)
                    .map(|i| [make(i + 5), make(i + 7)])
                    .collect::<Vec<_>>();
                let expanded = pairs
                    .iter()
                    .map(|&[a, b]| [a + offset[0], b + offset[1]])
                    .collect::<Vec<_>>();
                for h in [0, 1, 2, 3, 4, 18, 19, 64] {
                    let input = (0..4 * h * count).map(make).collect::<Vec<_>>();
                    let mut expected = input.clone();
                    F::radix4_forward(&mut expected, &expanded, delta);
                    let mut data = input.clone();
                    let packed: Vec<_> = pairs.iter().copied().map(F::pack_pair).collect();
                    assert!(
                        packed
                            .iter()
                            .copied()
                            .map(F::unpack_pair)
                            .eq(pairs.iter().copied())
                    );
                    F::radix4_forward_prepared(&mut data, &packed, offset, delta);
                    assert_eq!(data, expected);
                    F::radix4_inverse_prepared(&mut data, &packed, offset, delta);
                    assert_eq!(data, input);
                    F::radix4_forward_translated(&mut data, &pairs, offset, delta);
                    assert_eq!(data, expected);
                    F::radix4_inverse_translated(&mut data, &pairs, offset, delta);
                    assert_eq!(data, input);
                }
            }
        }
    };
}
check_translations!(translated_64, Binary64);
check_translations!(translated_128, Binary128);
