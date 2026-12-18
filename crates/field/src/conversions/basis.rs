//! Builds the basis conversion and Frobenius matrices at compile time.

use super::{Columns, blocks};
use crate::arithmetic::mul_for_basis;

// Images of z_1, ..., z_k in the corresponding polynomial basis. Fixing
// these roots distinguishes the isomorphism from its Frobenius conjugates.
// Plonky3, binary-field/src/clmul/basis.rs, lines 39-58:
// https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/src/clmul/basis.rs#L39-L58
const ROOTS64: [u128; 6] = [
    0x19c9_369f_278a_dc03,
    0xfc39_a481_a127_aa9d,
    0xae4a_b740_40e7_9118,
    0xed58_cafe_f8f2_2bc9,
    0xea6b_20d9_15fd_bb77,
    0x3f2a_7c50_1e89_8bcd,
];
const ROOTS128: [u128; 7] = [
    0x295a_c0b1_f473_1af9_676a_ac9f_a4b2_0b08,
    0x7959_d70c_e1ee_6942_53b8_5b64_02b1_e849,
    0x6cfe_46e8_277b_2e9d_f167_7bc1_710c_5c54,
    0xd748_3fda_e776_3b6f_f501_c92b_7a41_cc34,
    0x681c_6a8c_3679_2c02_92d6_dad7_72f9_2df5,
    0x496c_b27f_a3eb_e728_9596_0776_ef42_f90b,
    0x9cfc_a256_33f9_993f_4e1f_5110_70b2_3e78,
];

// The low terms of the degree-64 and degree-128 moduli pack into 0x1b and 0x87.
pub(super) const TOWER_TO_BINARY64: [u128; 64] = tower(&ROOTS64, 0x1b);
pub(super) const BINARY64_TO_TOWER: [u128; 64] = inverse(TOWER_TO_BINARY64);
pub(super) const TOWER_TO_BINARY128: [u128; 128] = tower(&ROOTS128, 0x87);
pub(super) const BINARY128_TO_TOWER: [u128; 128] = inverse(TOWER_TO_BINARY128);
pub(super) const QUADRATIC_TO_TOWER: [u128; 128] = quadratic_to_tower();
pub(super) const TOWER_TO_QUADRATIC: [u128; 128] = inverse(QUADRATIC_TO_TOWER);
pub(super) const QUADRATIC_TO_BINARY128: [u128; 128] =
    compose(&TOWER_TO_BINARY128, &QUADRATIC_TO_TOWER);
pub(super) const BINARY128_TO_QUADRATIC: [u128; 128] =
    compose(&TOWER_TO_QUADRATIC, &BINARY128_TO_TOWER);

// Share the doubling sequence 3, 6, ..., 48, the shift by 60 and the square
// root (127). Only towers store a matrix for 1, and only Binary128 for 64.
const POWERS: [usize; 9] = [1, 3, 6, 12, 24, 48, 60, 127, 64];
pub(super) const CONJUGATION: usize = POWERS.len() - 1;

// Binary64 uses the first block of each quadratic map. Smaller tower
// fields use the prefix of the tower map spanned by their own basis vectors.
pub(super) static BINARY_FROBENIUS: [[Columns; 4]; 8] = frobenius_maps(SQUARE, 1);
pub(super) static QUADRATIC_FROBENIUS: [[Columns; 3]; 7] = frobenius_maps(
    compose(
        &BINARY128_TO_QUADRATIC,
        &compose(&SQUARE, &QUADRATIC_TO_BINARY128),
    ),
    1,
);
pub(super) static TOWER_FROBENIUS: [[Columns; 3]; 8] = frobenius_maps(
    compose(&BINARY128_TO_TOWER, &compose(&SQUARE, &TOWER_TO_BINARY128)),
    0,
);

/// Computes a low-cost composition for each power using [Bellman–Ford].
/// Each entry gives the first step and the remaining power modulo D.
/// A conjugation costs one unit and a square costs two.
///
/// [Bellman–Ford]: https://en.wikipedia.org/wiki/Bellman%E2%80%93Ford_algorithm
pub(super) const fn steps<const D: usize>(scan_cost: u16, half_turn: bool) -> [(u8, u8); D] {
    let mut steps = [(0, 0); D];
    let mut costs = [u16::MAX; D];
    costs[0] = 0;
    let mut changed = true;
    while changed {
        changed = false;
        let mut i = 0;
        while i < POWERS.len() {
            let (power, cost) = match i {
                0 => (1, 2),
                CONJUGATION if half_turn => (D / 2, 1),
                _ => (POWERS[i], scan_cost),
            };
            let mut k = 0;
            while k < D {
                let next = (k + power) % D;
                let candidate = costs[k].saturating_add(cost);
                if candidate < costs[next] {
                    costs[next] = candidate;
                    steps[next] = (i as u8, k as u8);
                    changed = true;
                }
                k += 1;
            }
            i += 1;
        }
    }
    steps
}

/// Column i is the square of X^i in Binary128.
const SQUARE: [u128; 128] = {
    let mut columns = [0; 128];
    let mut i = 0;
    while i < 128 {
        columns[i] = mul_for_basis::<128>(1 << i, 1 << i, 0x87);
        i += 1;
    }
    columns
};

/// Builds the M consecutive entries of POWERS starting at `first`.
const fn frobenius_maps<const N: usize, const M: usize>(
    square: [u128; 128],
    first: usize,
) -> [[Columns; N]; M] {
    let mut current = square;
    let mut maps = [blocks(&square); M];
    let mut k = 1;
    let mut i = 0;
    while i < M {
        let power = POWERS[first + i];
        // F^127 is the inverse of F. The remaining powers are increasing.
        if power == 127 {
            maps[i] = blocks(&inverse(square));
        } else {
            while k < power {
                current = compose(&current, &square);
                k += 1;
            }
            maps[i] = blocks(&current);
        }
        i += 1;
    }
    maps
}

/// Builds the matrix that converts tower coordinates to polynomial coefficients.
const fn tower<const N: usize>(roots: &[u128], reduction: u128) -> [u128; N] {
    assert!(1 << roots.len() == N);
    let mut columns = [0; N];
    columns[0] = 1;
    let mut previous = 1;
    let mut level = 0;
    while level < roots.len() {
        let root = roots[level];
        assert!(mul_for_basis::<N>(root, root ^ previous, reduction) == 1);
        // The new upper half is the old basis multiplied by this generator.
        let half = 1 << level;
        let mut i = 0;
        while i < half {
            columns[half + i] = mul_for_basis::<N>(root, columns[i], reduction);
            i += 1;
        }
        previous = root;
        level += 1;
    }
    columns
}

/// Builds the conversion matrix from `Quadratic128` to `Tower128`.
const fn quadratic_to_tower() -> [u128; 128] {
    // The generator Y = A + B*z_7 must satisfy Y² + x*Y + 1 = 0.
    // Of the two roots, use the one with the smaller constant coordinate A.
    const A: u128 = 0x9b85_80e9_92ee_8074;
    const B: u128 = 0xaa82_b912_16e8_616f;
    const X: u128 = 2;
    const fn mul(a: u128, b: u128) -> u128 {
        mul_for_basis::<64>(a, b, 0x1b)
    }
    assert!(mul(B, ROOTS64[5]) == X);
    assert!(mul(A, A ^ X) ^ mul(B, B) == 1 && A < (A ^ X));

    let mut columns = [0; 128];
    let mut i = 0;
    while i < 64 {
        // a + b*Y = (a + A*b) + (B*b)*z_7. Convert each half to Tower64.
        columns[i] = BINARY64_TO_TOWER[i];
        let lo = apply(&BINARY64_TO_TOWER, mul(A, 1 << i));
        let hi = apply(&BINARY64_TO_TOWER, mul(B, 1 << i));
        columns[64 + i] = lo | (hi << 64);
        i += 1;
    }
    columns
}

/// Applies a basis conversion matrix to a single value at compile time.
const fn apply(columns: &[u128], mut bits: u128) -> u128 {
    let mut result = 0;
    while bits != 0 {
        result ^= columns[bits.trailing_zeros() as usize];
        bits &= bits - 1;
    }
    result
}

/// Builds one matrix that applies `inner` first and `outer` second.
const fn compose(outer: &[u128; 128], inner: &[u128; 128]) -> [u128; 128] {
    let mut columns = [0; 128];
    let mut i = 0;
    while i < 128 {
        columns[i] = apply(outer, inner[i]);
        i += 1;
    }
    columns
}

/// Inverts a basis conversion matrix using [Gauss–Jordan elimination] on columns.
///
/// [Gauss–Jordan elimination]: https://en.wikipedia.org/wiki/Gaussian_elimination#Finding_the_inverse_of_a_matrix
const fn inverse<const N: usize>(mut columns: [u128; N]) -> [u128; N] {
    let mut inv = [0; N];
    let mut i = 0;
    while i < N {
        inv[i] = 1 << i;
        i += 1;
    }
    i = 0;
    while i < N {
        let bit = 1 << i;
        let mut pivot = i;
        while pivot < N && columns[pivot] & bit == 0 {
            pivot += 1;
        }
        assert!(pivot < N, "singular field basis");
        columns.swap(i, pivot);
        inv.swap(i, pivot);
        let mut j = 0;
        while j < N {
            if i != j && columns[j] & bit != 0 {
                columns[j] ^= columns[i];
                inv[j] ^= inv[i];
            }
            j += 1;
        }
        i += 1;
    }
    inv
}
