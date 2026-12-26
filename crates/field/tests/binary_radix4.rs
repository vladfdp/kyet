//! Independent column-by-column butterfly checks, including SIMD tails.

use kyet_field::{Binary64, Binary128, Field};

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
                for h in [0, 1, 2, 3, 4, 8, 17] {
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
