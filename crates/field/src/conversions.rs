//! Linear maps for basis conversions and Frobenius powers. Each column
//! gives the output when only the corresponding input bit is set.

mod basis;
mod bulk;

use crate::{
    Binary64, Binary128, Field, Quadratic128, QuadraticExtension, Tower64, Tower128,
    arithmetic::PMULL,
};

type Columns = [u64; 64];

/// Extracts a 64×64 block from a conversion matrix. Its first input bit
/// is `start` and its first output bit is `shift`.
const fn block(columns: &[u128], start: usize, shift: usize) -> Columns {
    let mut result = [0; 64];
    let mut i = 0;
    while i < 64 {
        result[i] = (columns[start + i] >> shift) as u64;
        i += 1;
    }
    result
}

/// Applies a binary matrix, reading every supplied column.
#[inline]
fn scan(bits: u64, columns: &[u64]) -> u64 {
    let mut result = 0;
    for (i, &column) in columns.iter().enumerate() {
        let mask = 0u64.wrapping_sub((bits >> i) & 1);
        result ^= column & mask;
    }
    result
}

/// Splits a 128×128 conversion matrix into 64×64 blocks for `scan128`.
const fn blocks<const N: usize>(columns: &[u128; 128]) -> [Columns; N] {
    let mut result = [[0; 64]; N];
    result[0] = block(columns, 0, 0);
    result[1] = block(columns, 64, 0);
    result[2] = block(columns, 64, 64);
    if N == 4 {
        result[3] = block(columns, 0, 64);
    } else {
        // Maps preserving the low subfield can omit the fourth block.
        let mut i = 0;
        while i < 64 {
            assert!(columns[i] >> 64 == 0);
            i += 1;
        }
    }
    result
}

/// Converts a 128-bit field element to the target basis using the matrix blocks.
#[inline]
fn scan128<const N: usize>(bits: u128, matrix: &[Columns; N]) -> u128 {
    let a = bits as u64;
    let b = (bits >> 64) as u64;
    let lo = scan(a, &matrix[0]) ^ scan(b, &matrix[1]);
    let mut hi = scan(b, &matrix[2]);
    if N == 4 {
        hi ^= scan(a, &matrix[3]);
    }
    u128::from(lo) | (u128::from(hi) << 64)
}

/// Converts a public field element using a lookup table for each byte position.
macro_rules! lookup {
    ($word:ty, $bits:expr, $columns:expr) => {{
        const BYTES: usize = size_of::<$word>();
        static TABLE: [[$word; 256]; BYTES] = {
            let mut table = [[0; 256]; BYTES];
            let mut i = 0;
            while i < BYTES {
                let mut byte = 1usize;
                while byte < 256 {
                    let bit = 8 * i + byte.trailing_zeros() as usize;
                    table[i][byte] = table[i][byte & (byte - 1)] ^ $columns[bit] as $word;
                    byte += 1;
                }
                i += 1;
            }
            table
        };
        // Cache the row addresses for repeated conversions.
        static ROWS: [&[$word; 256]; BYTES] = {
            let mut rows = [&TABLE[0]; BYTES];
            let mut i = 1;
            while i < BYTES {
                rows[i] = &TABLE[i];
                i += 1;
            }
            rows
        };
        let bits = $bits;
        let mut result = 0;
        for (i, row) in ROWS.iter().enumerate() {
            let byte = (bits >> (8 * i)) & 0xff;
            result ^= row[byte as usize];
        }
        result
    }};
}

/// Applies a precomputed sequence of native steps for a reduced power.
#[inline(always)]
fn frobenius<T>(mut x: T, mut k: usize, steps: &[(u8, u8)], step: impl Fn(T, usize) -> T) -> T {
    while k != 0 {
        let (i, rest) = steps[k];
        x = step(x, i as usize);
        k = rest as usize;
    }
    x
}

/// Restricts a nonidentity Frobenius power to the first N tower vectors.
#[inline(always)]
pub(crate) fn tower_frobenius<const N: usize>(
    bits: u128,
    k: usize,
    conjugate: impl Fn(u128) -> u128,
) -> u128 {
    // A tower square is itself a scan. For the larger layers, composing
    // with conjugation also saves scans away from the half-degree power.
    let steps = const { &basis::steps::<N>(2, N >= 32) };
    frobenius(bits, k, steps, |bits, i| {
        if N >= 32 && i == basis::CONJUGATION {
            return conjugate(bits);
        }
        let map = &basis::TOWER_FROBENIUS[i];
        if N == 128 {
            scan128(bits, map)
        } else {
            u128::from(scan(bits as u64, &map[0][..N]))
        }
    })
}

impl Binary64 {
    /// Restricts the quadratic maps to their constant coordinate.
    #[inline]
    pub(crate) fn frobenius_map(self, k: usize) -> Self {
        let steps = const { &basis::steps::<64>(if PMULL { 4 } else { 3 }, false) };
        frobenius(self, k, steps, |x, i| match i {
            0 => x.square(),
            _ => Self::from_bits(scan(x.to_bits(), &basis::QUADRATIC_FROBENIUS[i - 1][0])).unwrap(),
        })
    }

    /// Changes to the tower basis. The image of X is `0x4d12d23e481d71dd`.
    #[inline]
    pub fn to_tower(self) -> Tower64 {
        static MATRIX: Columns = block(&basis::BINARY64_TO_TOWER, 0, 0);
        Tower64::from_bits(scan(self.to_bits(), &MATRIX)).unwrap()
    }

    /// Like [`Self::to_tower`], using input-indexed tables for public values only.
    #[inline]
    pub fn to_tower_public(self) -> Tower64 {
        Tower64::from_bits(lookup!(u64, self.to_bits(), basis::BINARY64_TO_TOWER)).unwrap()
    }
}

impl Tower64 {
    /// Changes to the polynomial basis, inverting [`Binary64::to_tower`].
    #[inline]
    pub fn to_binary(self) -> Binary64 {
        static MATRIX: Columns = block(&basis::TOWER_TO_BINARY64, 0, 0);
        Binary64::from_bits(scan(self.to_bits(), &MATRIX)).unwrap()
    }

    /// Like [`Self::to_binary`], using input-indexed tables for public values only.
    #[inline]
    pub fn to_binary_public(self) -> Binary64 {
        Binary64::from_bits(lookup!(u64, self.to_bits(), basis::TOWER_TO_BINARY64)).unwrap()
    }
}

impl Binary128 {
    /// Composes native maps and polynomial squares.
    #[inline]
    pub(crate) fn frobenius_map(self, k: usize) -> Self {
        let steps = const { &basis::steps::<128>(if PMULL { 8 } else { 4 }, false) };
        frobenius(self, k, steps, |x, i| match i {
            0 => x.square(),
            _ => Self::from_bits(scan128(x.to_bits(), &basis::BINARY_FROBENIUS[i - 1])).unwrap(),
        })
    }

    /// Changes from the GHASH polynomial basis to the recursive tower basis.
    #[inline]
    pub fn to_tower(self) -> Tower128 {
        static MATRIX: [Columns; 4] = blocks(&basis::BINARY128_TO_TOWER);
        Tower128::from_bits(scan128(self.to_bits(), &MATRIX)).unwrap()
    }

    /// Like [`Self::to_tower`], using input-indexed tables for public values only.
    #[inline]
    pub fn to_tower_public(self) -> Tower128 {
        Tower128::from_bits(lookup!(u128, self.to_bits(), basis::BINARY128_TO_TOWER)).unwrap()
    }

    /// Changes to the quadratic basis over [`Binary64`].
    #[inline]
    pub fn to_quadratic(self) -> Quadratic128 {
        static MATRIX: [Columns; 4] = blocks(&basis::BINARY128_TO_QUADRATIC);
        Quadratic128::from_word(scan128(self.to_bits(), &MATRIX))
    }

    /// Like [`Self::to_quadratic`], using input-indexed tables for public values only.
    #[inline]
    pub fn to_quadratic_public(self) -> Quadratic128 {
        Quadratic128::from_word(lookup!(u128, self.to_bits(), basis::BINARY128_TO_QUADRATIC))
    }
}

impl Quadratic128 {
    /// Uses conjugation at power 64 and coordinate squares for short runs.
    #[inline(always)]
    pub(crate) fn frobenius_map(mut self, power: usize) -> Self {
        const FIRST_MAP: usize = if PMULL { 12 } else { 4 };
        let k = power % 128;
        if k % 64 >= FIRST_MAP {
            let steps = const { &basis::steps::<128>(if PMULL { 8 } else { 3 }, true) };
            return frobenius(self, k, steps, |x, i| match i {
                0 => x.square(),
                basis::CONJUGATION => x.conjugate(),
                _ => Self::from_word(scan128(x.word(), &basis::QUADRATIC_FROBENIUS[i - 1])),
            });
        }
        if k >= 64 {
            self = self.conjugate();
        }
        (0..k % 64).fold(self, |x, _| x.square())
    }

    // The conversion matrices expect the constant coordinate in the low half.
    fn word(self) -> u128 {
        let (a, b) = self.into_components();
        u128::from(a.to_bits()) | (u128::from(b.to_bits()) << 64)
    }

    fn from_word(bits: u128) -> Self {
        Self::new(
            Binary64::from_bits(bits as u64).unwrap(),
            Binary64::from_bits((bits >> 64) as u64).unwrap(),
        )
    }

    /// Converts the same element to the GHASH polynomial basis.
    #[inline]
    pub fn to_binary(self) -> Binary128 {
        static MATRIX: [Columns; 4] = blocks(&basis::QUADRATIC_TO_BINARY128);
        Binary128::from_bits(scan128(self.word(), &MATRIX)).unwrap()
    }

    /// Like [`Self::to_binary`], using input-indexed tables for public values only.
    #[inline]
    pub fn to_binary_public(self) -> Binary128 {
        Binary128::from_bits(lookup!(u128, self.word(), basis::QUADRATIC_TO_BINARY128)).unwrap()
    }

    /// Changes to the tower basis, extending [`Binary64::to_tower`] on constants.
    #[inline]
    pub fn to_tower(self) -> Tower128 {
        static MATRIX: [Columns; 3] = blocks(&basis::QUADRATIC_TO_TOWER);
        Tower128::from_bits(scan128(self.word(), &MATRIX)).unwrap()
    }

    /// Like [`Self::to_tower`], using input-indexed tables for public values only.
    #[inline]
    pub fn to_tower_public(self) -> Tower128 {
        Tower128::from_bits(lookup!(u128, self.word(), basis::QUADRATIC_TO_TOWER)).unwrap()
    }
}

impl Tower128 {
    /// Changes to the GHASH polynomial basis, inverting [`Binary128::to_tower`].
    #[inline]
    pub fn to_binary(self) -> Binary128 {
        static MATRIX: [Columns; 4] = blocks(&basis::TOWER_TO_BINARY128);
        Binary128::from_bits(scan128(self.to_bits(), &MATRIX)).unwrap()
    }

    /// Like [`Self::to_binary`], using input-indexed tables for public values only.
    #[inline]
    pub fn to_binary_public(self) -> Binary128 {
        Binary128::from_bits(lookup!(u128, self.to_bits(), basis::TOWER_TO_BINARY128)).unwrap()
    }

    /// Changes to the quadratic basis, extending [`Tower64::to_binary`] on constants.
    #[inline]
    pub fn to_quadratic(self) -> Quadratic128 {
        if cfg!(all(
            target_arch = "aarch64",
            target_vendor = "apple",
            target_feature = "aes",
            target_feature = "neon"
        )) {
            // Column 64 is the image H + C*Y of z_7. With PMULL, two
            // Binary64 products cost less here than a third column scan.
            let (h, c) = Quadratic128::from_word(basis::TOWER_TO_QUADRATIC[64]).into_components();
            let (u, v) = self.into_components();
            let s = v.to_binary();
            Quadratic128::new(u.to_binary() + s * h, s * c)
        } else {
            static MATRIX: [Columns; 3] = blocks(&basis::TOWER_TO_QUADRATIC);
            Quadratic128::from_word(scan128(self.to_bits(), &MATRIX))
        }
    }

    /// Like [`Self::to_quadratic`], using input-indexed tables for public values only.
    #[inline]
    pub fn to_quadratic_public(self) -> Quadratic128 {
        Quadratic128::from_word(lookup!(u128, self.to_bits(), basis::TOWER_TO_QUADRATIC))
    }
}
