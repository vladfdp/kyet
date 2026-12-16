//! Compile-time construction. Column j is the image of input bit j.
//! Both sizes use u128 during generation so they share the same elimination.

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

// Express z_7 over Binary64, so z_7^2 = beta*z_7 + 1, beta = R(z_6).
// The image Y = A + B*z_7 must satisfy Y^2 + x*Y + 1 = 0.
// Hence B*beta = x and A^2 + x*A + B^2 = 1. Choose the smaller of A and A+x.
const fn quadratic_to_tower() -> [u128; 128] {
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
        // a + b*Y maps to (P(a + A*b), P(B*b)) in tower coordinates.
        columns[i] = BINARY64_TO_TOWER[i];
        let lo = apply(&BINARY64_TO_TOWER, mul(A, 1 << i));
        let hi = apply(&BINARY64_TO_TOWER, mul(B, 1 << i));
        columns[64 + i] = lo | (hi << 64);
        i += 1;
    }
    columns
}

const fn apply(columns: &[u128], mut bits: u128) -> u128 {
    let mut result = 0;
    while bits != 0 {
        result ^= columns[bits.trailing_zeros() as usize];
        bits &= bits - 1;
    }
    result
}

const fn compose(outer: &[u128; 128], inner: &[u128; 128]) -> [u128; 128] {
    let mut columns = [0; 128];
    let mut i = 0;
    while i < 128 {
        columns[i] = apply(outer, inner[i]);
        i += 1;
    }
    columns
}

// Gauss-Jordan on columns. Apply the same column operations to the identity.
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
