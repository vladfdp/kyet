//! Agreement of packed tower butterflies with polynomial-basis arithmetic.

use kyet_field::{Field, Tower8, Tower64, Tower128, TowerButterflies, TowerRadix4};
use std::panic::{AssertUnwindSafe, catch_unwind};

macro_rules! check {
    ($name:ident,$field:ty,$forward:ident,$inverse:ident) => {
        #[test]
        fn $name() {
            let maps = TowerButterflies::new();
            let check = |h: usize, triples: &[[u8; 3]]| {
                let mut seed = 0x5df0_317a_f098_d41b_c38d_ec69_a731_314d_u128;
                let input = (0..4 * h * triples.len())
                    .map(|_| {
                        seed ^= seed << 13;
                        seed ^= seed >> 7;
                        seed ^= seed << 17;
                        <$field>::from_bits(seed as _).unwrap()
                    })
                    .collect::<Vec<_>>();
                let mut expected = input.iter().map(|x| x.to_binary()).collect::<Vec<_>>();
                let mut factors = Vec::new();
                for (chunk, &t) in expected.chunks_exact_mut(4 * h).zip(triples) {
                    let [p, q, r] = t.map(|x| Tower8::from_bits(x).unwrap());
                    factors.push(maps.prepare_radix4(p, q, r));
                    let [p, q, r] = t.map(|x| <$field>::from_bits(x as _).unwrap().to_binary());
                    let (a, b) = chunk.split_at_mut(2 * h);
                    for (a, b) in a.iter_mut().zip(b) {
                        *a += p * *b;
                        *b += *a;
                    }
                    for (child, twiddle) in chunk.chunks_exact_mut(2 * h).zip([q, r]) {
                        let (a, b) = child.split_at_mut(h);
                        for (a, b) in a.iter_mut().zip(b) {
                            *a += twiddle * *b;
                            *b += *a;
                        }
                    }
                }
                let expected = expected.iter().map(|x| x.to_tower()).collect::<Vec<_>>();
                let mut actual = input.clone();
                TowerRadix4::$forward(&mut actual, &factors);
                assert_eq!(actual, expected);
                TowerRadix4::$inverse(&mut actual, &factors);
                assert_eq!(actual, input);
            };
            for h in [1, 2, 4, 8, 16, 32, 64, 128, 256] {
                check(h, &[[0, 0, 97], [1, 84, 255]]);
                check(h, &[[1, 0, 17], [0, 1, 71]]);
                check(h, &[[0, 1, 33], [0, 0, 0]]);
            }
            // Every byte factor appears in each of the three positions.
            let triples = (0..=u8::MAX)
                .map(|p| [p, p.rotate_left(3), !p])
                .collect::<Vec<_>>();
            check(1, &triples);
            check(2, &triples);
            let triple = maps.prepare_radix4(Tower8::ONE, Tower8::ZERO, Tower8::ONE);
            for (n, k) in [(0, 1), (2, 1), (4, 0), (4, 2), (6, 1), (16, 3)] {
                let mut data = vec![<$field>::ONE; n];
                let factors = vec![triple; k];
                for call in [TowerRadix4::$forward, TowerRadix4::$inverse] {
                    assert!(catch_unwind(AssertUnwindSafe(|| call(&mut data, &factors))).is_err());
                    assert!(data.iter().all(|&x| x == <$field>::ONE));
                }
            }
        }
    };
}

check!(tower64_pairs, Tower64, forward64, inverse64);
check!(tower128_pairs, Tower128, forward128, inverse128);

macro_rules! check_tail {
    ($name:ident,$f:ty,$forward:ident,$inverse:ident) => {
        #[test]
        fn $name() {
            let maps = TowerButterflies::new();
            let v = Tower8::from_bits(0x10).unwrap().try_inverse().unwrap();
            let tail = maps.prepare_tail(v);
            for count in [2, 6, 16, 128] {
                let byte = |i: usize| (i as u8).wrapping_mul(151);
                let factors = (0..count)
                    .map(|j| {
                        maps.prepare_radix4(
                            Tower8::ONE,
                            Tower8::from_bits(byte(j * 2)).unwrap(),
                            Tower8::from_bits(byte(j * 2 + 1)).unwrap(),
                        )
                    })
                    .collect::<Vec<_>>();
                let source = (0..4 * count)
                    .map(|i| {
                        let x =
                            (i as u128 + 1).wrapping_mul(0x984f_2de4_8228_5406_7a20_ecc1_2053_91c1);
                        <$f>::from_bits(x as _).unwrap()
                    })
                    .collect::<Vec<_>>();
                let mut expected = source.clone();
                for (i, [a, b]) in expected.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                    let upper = if i >= count { v.to_bits() } else { 0 };
                    let t = <$f>::from_bits(u16::from_le_bytes([byte(i), upper]) as _).unwrap();
                    *a = (a.to_binary() + b.to_binary() * t.to_binary()).to_tower();
                    *b += *a;
                }
                let mut data = source.clone();
                tail.$forward(&mut data, &factors);
                assert_eq!(data, expected);
                tail.$inverse(&mut data, &factors);
                assert_eq!(data, source);
                let wrong = &factors[1..];
                assert!(
                    catch_unwind(AssertUnwindSafe(|| tail.$forward(&mut data, wrong))).is_err()
                );
                assert_eq!(data, source);
            }
        }
    };
}

check_tail!(tail64, Tower64, forward64, inverse64);
check_tail!(tail128, Tower128, forward128, inverse128);

#[test]
#[should_panic]
fn rejects_incompatible_upper_byte() {
    TowerButterflies::new().prepare_tail(Tower8::ZERO);
}
