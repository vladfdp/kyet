//! Reusable four-bit positional tables for a shared mixed-fold challenge.

use kyet_field::{Binary64, ExtensionField, Quadratic128};

/// Returns row-major pairs of reduced constant and linear coordinates.
///
/// Entry `i` of row `j` is the challenge times the base element with coefficient
/// word `i << (4*j)`. The map occupies 256 bytes per row. Directly indexing it
/// by a difference requires that difference to be public.
///
/// # Panics
///
/// Panics unless `rows` is 1, 2, 4, 8 or 16.
pub fn prepare(r: Quadratic128, rows: usize) -> Vec<u64> {
    assert!(matches!(rows, 1 | 2 | 4 | 8 | 16));
    let mut map = Vec::with_capacity(32 * rows);
    for j in 0..rows {
        for digit in 0..16 {
            let multiple = Binary64::from_bits(digit << (4 * j)).unwrap();
            let (constant, linear) = r.mul_base(multiple).into_components();
            map.extend([constant.to_bits(), linear.to_bits()]);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyet_field::Field;

    fn base(word: u64) -> Binary64 {
        Binary64::from_bits(word).unwrap()
    }

    // Model grouping independently of the shader's limb shifts and reductions.
    fn apply(map: &[u64], d: u64) -> Quadratic128 {
        let rows = map.len() / 32;
        let mut acc = Quadratic128::ZERO;
        for g in (0..16 / rows).rev() {
            if g + 1 < 16 / rows {
                acc = acc.mul_base(base(1 << (4 * rows)));
            }
            for j in 0..rows {
                let i = (d >> (4 * (g * rows + j))) & 15;
                let offset = 32 * j + 2 * i as usize;
                acc += Quadratic128::new(base(map[offset]), base(map[offset + 1]));
            }
        }
        acc
    }

    #[test]
    fn all_positions_and_challenges() {
        let mut state = 42u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let h = base(1 << 63);
        let challenges = [
            Quadratic128::ZERO,
            Quadratic128::ONE,
            Quadratic128::new(Binary64::ZERO, Binary64::ONE),
            Quadratic128::new(base(2), h),
            Quadratic128::new(h, base(u64::MAX)),
        ];
        for r in challenges.into_iter().chain(
            (0..8)
                .map(|_| Quadratic128::new(base(next()), base(next())))
                .collect::<Vec<_>>(),
        ) {
            let mut cases = vec![0, u64::MAX];
            for j in 0..16 {
                cases.extend((0..16).map(|digit| digit << (4 * j)));
            }
            cases.extend((0..128).map(|_| next()));
            for rows in [1, 2, 4, 8, 16] {
                let map = prepare(r, rows);
                assert_eq!(map.len() * 8, 256 * rows);
                for &d in &cases {
                    assert_eq!(apply(&map, d), r.mul_base(base(d)), "d={d:#x}, k={rows}");
                }
            }
        }
    }
}
