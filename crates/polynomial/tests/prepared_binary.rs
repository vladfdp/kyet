//! Prepared affine factors, both directions, odd sizes, non-Cantor shifts and widths.

use kyet_field::{Binary64, Binary128, Field};
use kyet_polynomial::{AdditiveNtt, AdditiveNttError};

macro_rules! check {
    ($name:ident,$f:ty) => {
        #[test]
        fn $name() {
            type F = $f;
            let f = |v: u128| F::from_bits(v as _).unwrap();
            let shift = f(0x651eab56cf069e25c9ed983ac34e2643);
            let mut v = 0xe7d21afd627561ab03df7ce14ab005cf_u128;
            for m in (0..=9).chain([13, 14]) {
                let basis = (0..m).map(|i| f(1u128 << i)).collect::<Vec<_>>();
                let domains = [
                    AdditiveNtt::<F>::cantor(m, F::ZERO).unwrap(),
                    AdditiveNtt::<F>::cantor(m, shift).unwrap(),
                    AdditiveNtt::new(&basis, shift).unwrap(),
                ];
                for domain in &domains {
                    let prepared = domain.prepare_radix4();
                    let mut invalid = [F::ONE; 3];
                    assert_eq!(
                        prepared.forward_batch(&mut invalid, 0),
                        Err(AdditiveNttError::ZeroWidth)
                    );
                    assert_eq!(
                        prepared.inverse_batch(&mut invalid, usize::MAX),
                        Err(AdditiveNttError::DomainTooLarge)
                    );
                    assert!(prepared.forward(&mut invalid).is_err());
                    assert!(prepared.inverse(&mut invalid).is_err());
                    assert_eq!(invalid, [F::ONE; 3]);
                    for &width in if m < 10 {
                        &[1, 2, 3, 4, 7, 8][..]
                    } else {
                        &[1, 3][..]
                    } {
                        let source = (0..width * domain.size())
                            .map(|_| {
                                v ^= v << 17;
                                v ^= v >> 5;
                                v ^= v << 37;
                                f(v)
                            })
                            .collect::<Vec<_>>();
                        let mut reference = source.clone();
                        let mut data = source.clone();
                        domain.forward_batch(&mut reference, width).unwrap();
                        prepared.forward_batch(&mut data, width).unwrap();
                        assert_eq!(data, reference, "m={m}, width={width}");
                        prepared.inverse_batch(&mut data, width).unwrap();
                        assert_eq!(data, source);
                        prepared.inverse_batch(&mut data, width).unwrap();
                        reference.copy_from_slice(&source);
                        domain.inverse_batch(&mut reference, width).unwrap();
                        assert_eq!(data, reference);
                    }
                }
            }
        }
    };
}
check!(prepared_64, Binary64);
check!(prepared_128, Binary128);

#[cfg(feature = "parallel")]
mod parallel {
    use super::*;
    use rayon::ThreadPoolBuilder;

    macro_rules! check_parallel {
        ($name:ident,$f:ty) => {
            #[test]
            fn $name() {
                type F = $f;
                let make = |i: u128| F::from_bits(i as _).unwrap();
                let shift = make(0xeffa_ead2_1a14_bcce_f3ba_947b_2903_5674);
                for workers in [1, 3, 8] {
                    let pool = ThreadPoolBuilder::new()
                        .num_threads(workers)
                        .build()
                        .unwrap();
                    pool.install(|| {
                        for m in [0, 7, 13, 14, 15, 16, 17] {
                            let domain = if m % 3 == 0 {
                                let directions = (0..m).map(|i| make(1 << i)).collect::<Vec<_>>();
                                AdditiveNtt::<F>::new(&directions, shift).unwrap()
                            } else {
                                AdditiveNtt::<F>::cantor(
                                    m,
                                    if m % 2 == 0 { F::ZERO } else { shift },
                                )
                                .unwrap()
                            };
                            let plan = domain.prepare_radix4();
                            let source =
                                (0..domain.size())
                                    .map(|i| {
                                        make((i as u128 + 1).wrapping_mul(
                                            0x4b72_fabe_31ad_946c_1735_2f8d_e523_0119,
                                        ))
                                    })
                                    .collect::<Vec<_>>();
                            let mut expected = source.clone();
                            let mut data = source.clone();
                            assert!(plan.forward_parallel(&mut data[1..]).is_err());
                            assert!(plan.inverse_parallel(&mut data[1..]).is_err());
                            assert_eq!(data, source);
                            domain.forward(&mut expected).unwrap();
                            plan.forward_parallel(&mut data).unwrap();
                            assert_eq!(data, expected);
                            plan.inverse_parallel(&mut data).unwrap();
                            assert_eq!(data, source);
                            expected.copy_from_slice(&source);
                            domain.inverse(&mut expected).unwrap();
                            plan.inverse_parallel(&mut data).unwrap();
                            assert_eq!(data, expected);
                        }
                    });
                }
            }
        };
    }
    check_parallel!(parallel_64, Binary64);
    check_parallel!(parallel_128, Binary128);
}

#[test]
fn million_point_high_bits() {
    // At 2^20 the last layer uses all nine high bits of the block index.
    // The highest normalized basis element is the product of all w_i.
    type F = Binary64;
    let domain =
        AdditiveNtt::<F>::cantor(20, F::from_bits(0xec1c_57ab_5203_ded5).unwrap()).unwrap();
    let prepared = domain.prepare_radix4();
    let mut data = vec![F::ZERO; domain.size()];
    let last = data.len() - 1;
    data[last] = F::ONE;
    prepared.forward(&mut data).unwrap();
    for index in [
        0,
        1,
        1023,
        2047,
        2048,
        2049,
        32899,
        last / 2,
        last - 1,
        last,
    ] {
        let mut x = domain.point(index).unwrap();
        let mut expected = F::ONE;
        for _ in 0..20 {
            expected *= x;
            x = x.square() + x;
        }
        assert_eq!(data[index], expected, "point {index}");
    }
    prepared.inverse(&mut data).unwrap();
    assert_eq!(data[last], F::ONE);
    assert!(data[..last].iter().all(Field::is_zero));
}

#[test]
fn wide_rows_without_inner_tiles() {
    type F = Binary64;
    let domain = AdditiveNtt::<F>::cantor(4, F::ONE).unwrap();
    let plan = domain.prepare_radix4();
    let width = 4097;
    let mut data = (0..domain.size() * width)
        .map(|i| F::from_bits(i as u64).unwrap())
        .collect::<Vec<_>>();
    let mut expected = data.clone();
    domain.forward_batch(&mut expected, width).unwrap();
    plan.forward_batch(&mut data, width).unwrap();
    assert_eq!(expected, data);
    plan.inverse_batch(&mut data, width).unwrap();
    assert!(
        data.iter()
            .enumerate()
            .all(|(i, x)| x.to_bits() == i as u64)
    );
}
