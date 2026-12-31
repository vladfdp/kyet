use kyet_field::{Field, Tower8, Tower16, TowerButterflies};

fn exercise<F: Field>(
    factors: &[F],
    operands: &[F],
    forward: impl Fn(&mut [F], &mut [F], F),
    inverse: impl Fn(&mut [F], &mut [F], F),
) {
    for &t in factors {
        let mut a = operands.to_vec();
        let mut b = operands.to_vec();
        a.reverse();
        let original = (a.clone(), b.clone());
        forward(&mut a, &mut b, t);
        for i in 0..a.len() {
            let x = original.0[i];
            let y = original.1[i];
            assert_eq!(a[i], x + t * y);
            assert_eq!(b[i], x + (t + F::ONE) * y);
        }
        inverse(&mut a, &mut b, t);
        assert_eq!((a, b), original);
    }
}

#[test]
fn every_byte_product_and_partial_vectors() {
    let table = TowerButterflies::new();
    let words: Vec<_> = (0..=255).map(|w| Tower8::from_bits(w).unwrap()).collect();
    for n in [0, 1, 7, 15, 16, 17, 31, 32, 33, 256] {
        exercise(
            &words,
            &words[..n],
            |a, b, t| table.forward8(a, b, t),
            |a, b, t| table.inverse8(a, b, t),
        );
    }
}

#[test]
fn quadratic_basis_and_high_bytes() {
    let table = TowerButterflies::default();
    let mut words = vec![Tower16::ZERO, Tower16::ONE];
    words.extend((0..16).map(|i| Tower16::from_bits(1 << i).unwrap()));
    words.extend((1..=31).map(|i| Tower16::from_bits(0x8111u16.wrapping_mul(i)).unwrap()));
    words.push(Tower16::from_bits(65535).unwrap());
    for n in [0, 1, 15, 16, 17, 31, 32, 33, words.len()] {
        exercise(
            &words,
            &words[..n],
            |a, b, t| table.forward16(a, b, t),
            |a, b, t| table.inverse16(a, b, t),
        );
    }
}

#[test]
fn mismatch_panics_before_writes() {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let table = TowerButterflies::new();
    let mut a = [Tower16::ONE; 17];
    let mut b = [Tower16::ZERO; 16];
    let result = catch_unwind(AssertUnwindSafe(|| {
        table.inverse16(&mut a, &mut b, Tower16::ONE)
    }));
    assert!(result.is_err());
    assert_eq!(a, [Tower16::ONE; 17]);
    assert_eq!(b, [Tower16::ZERO; 16]);
}
