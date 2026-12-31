//! Portable controls for fixed-challenge multiplication as a binary linear map.

use kyet_field::{Binary64, ExtensionField, Field, Quadratic128};

fn base(bits: u64) -> Binary64 {
    Binary64::from_bits(bits).unwrap()
}

// Build the images of 1, X, ..., X^63 and, at degree 128, Y through X^63 Y.
// Reducing Y² = 1 + XY gives (a + bY)Y = b + (a + Xb)Y.
fn columns(r: Quadratic128, degree: usize) -> Vec<Quadratic128> {
    let (a, b) = r.into_components();
    let mut result = Vec::with_capacity(degree);
    for mut weight in [r, Quadratic128::new(b, a + b * base(2))]
        .into_iter()
        .take(degree / 64)
    {
        for _ in 0..64 {
            result.push(weight);
            weight = weight.mul_base(base(2));
        }
    }
    result
}

fn scan(cols: &[Quadratic128], x: u128) -> Quadratic128 {
    let (mut lo, mut hi) = (0, 0);
    for (i, &col) in cols.iter().enumerate() {
        let mask = 0u64.wrapping_sub(((x >> i) & 1) as u64);
        let (a, b) = col.into_components();
        lo ^= a.to_bits() & mask;
        hi ^= b.to_bits() & mask;
    }
    Quadratic128::new(base(lo), base(hi))
}

fn table(cols: &[Quadratic128], width: usize) -> Vec<Quadratic128> {
    let mut result = Vec::new();
    for group in cols.chunks_exact(width) {
        for digit in 0..1 << width {
            result.push(scan(group, digit));
        }
    }
    result
}

fn lookup_public(map: &[Quadratic128], width: usize, bits: u128) -> Quadratic128 {
    let mut result = Quadratic128::ZERO;
    for (row, entries) in map.chunks_exact(1 << width).enumerate() {
        let digit = (bits >> (row * width)) as usize & (entries.len() - 1);
        result += entries[digit];
    }
    result
}

#[test]
fn fixed_and_public_maps_agree_on_mixed_and_extension_products() {
    let mut state = 42u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..8 {
        let r = Quadratic128::new(base(next()), base(next()));
        for degree in [64usize, 128] {
            let cols = columns(r, degree);
            let nibble = table(&cols, 4);
            let byte = table(&cols, 8);
            assert_eq!(cols.len() * 16, degree * 16);
            assert_eq!(nibble.len() * 16, degree / 64 * 4096);
            assert_eq!(byte.len() * 16, degree / 64 * 32768);
            for _ in 0..128 {
                let mut sample = || {
                    let lo = base(next());
                    let hi = if degree == 64 {
                        Binary64::ZERO
                    } else {
                        base(next())
                    };
                    Quadratic128::new(lo, hi)
                };
                let (a, b) = (sample(), sample());
                let d = a + b;
                let (lo, hi) = d.into_components();
                let bits = u128::from(lo.to_bits()) | (u128::from(hi.to_bits()) << 64);
                let product = if degree == 64 { r.mul_base(lo) } else { r * d };
                for mapped in [
                    scan(&cols, bits),
                    lookup_public(&nibble, 4, bits),
                    lookup_public(&byte, 8, bits),
                ] {
                    assert_eq!(mapped, product);
                    assert_eq!(a + mapped, (Quadratic128::ONE - r) * a + r * b);
                    assert_eq!(d + mapped, d * (Quadratic128::ONE - r));
                }
            }
        }
    }
}
