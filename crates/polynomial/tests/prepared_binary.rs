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
