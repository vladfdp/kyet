//! Local cross-target smoke test of the mixed last layer.
use kyet_field::{Field, Tower8, Tower64, Tower128, TowerButterflies};
fn main() {
    let maps = TowerButterflies::new();
    let v = Tower8::from_bits(0x10).unwrap().try_inverse().unwrap();
    let tail = maps.prepare_tail(v);
    let t = |i: usize| Tower8::from_bits((i as u8).wrapping_mul(89)).unwrap();
    let factors = (0..128)
        .map(|j| maps.prepare_radix4(Tower8::ONE, t(2 * j), t(2 * j + 1)))
        .collect::<Vec<_>>();
    macro_rules! field {
        ($field:ty,$forward:ident,$inverse:ident) => {
            let mut s = 0x65ab_3814_8a85_b845_412e_d3f0_c6bf_b031_u128;
            let source = (0..512)
                .map(|_| {
                    s ^= s << 13;
                    s ^= s >> 7;
                    s ^= s << 17;
                    <$field>::from_bits(s as _).unwrap()
                })
                .collect::<Vec<_>>();
            let mut actual = source.clone();
            let mut expected = source.clone();
            for (j, [a, b]) in expected.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let bits = u16::from(t(j).to_bits())
                    + if j >= 128 {
                        u16::from(v.to_bits()) << 8
                    } else {
                        0
                    };
                *a += <$field>::from_bits(bits as _).unwrap() * *b;
                *b += *a;
            }
            tail.$forward(&mut actual, &factors);
            assert_eq!(actual, expected);
            tail.$inverse(&mut actual, &factors);
            assert_eq!(actual, source);
        };
    }
    field!(Tower64, forward64, inverse64);
    field!(Tower128, forward128, inverse128);
    println!("Passed both towers, all 256 factors, both directions.");
}
