//! Representation-level binary polynomial arithmetic.

/// Polynomial multiplication for compile-time basis construction. The low
/// terms of the monic degree-N modulus are supplied in `reduction`.
pub(crate) const fn mul_for_basis<const N: usize>(
    mut a: u128,
    mut b: u128,
    reduction: u128,
) -> u128 {
    let mask = u128::MAX >> (128 - N);
    let mut product = 0;
    while b != 0 {
        if b & 1 != 0 {
            product ^= a;
        }
        // A carry represents X^N, which reduces to the low terms of the modulus.
        let carry = a >> (N - 1);
        a = (a << 1) & mask;
        if carry != 0 {
            a ^= reduction;
        }
        b >>= 1;
    }
    product
}

/// Forms the full carryless product of two 64-bit coefficient words using PMULL.
#[cfg(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon"
))]
#[allow(unsafe_code)]
fn carryless_mul64(lhs: u64, rhs: u64) -> u128 {
    // SAFETY: this function is compiled only with `aes` (which includes PMULL)
    // and `neon` enabled for the entire target.
    unsafe { core::arch::aarch64::vmull_p64(lhs, rhs) }
}

/// Forms the full carryless product of two 64-bit coefficient words.
#[cfg(not(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon"
)))]
fn carryless_mul64(lhs: u64, rhs: u64) -> u128 {
    let lhs = u128::from(lhs);
    if rhs == 0 {
        return 0;
    }
    if rhs.is_power_of_two() {
        return lhs << rhs.trailing_zeros();
    }

    // Tabulate the polynomial multiples for all four-bit windows. Selecting
    // entries and skipping leading zero windows are operand-dependent.
    let mut multiples = [0; 16];
    for bit in 0..4 {
        let half = 1 << bit;
        for i in 0..half {
            multiples[half + i] = multiples[i] ^ (lhs << bit);
        }
    }

    // Skip only complete leading zero windows, then work from high to low.
    let mut shift = u64::BITS - (rhs.leading_zeros() & !3);
    let mut product = 0;
    while shift != 0 {
        shift -= 4;
        product = (product << 4) ^ multiples[((rhs >> shift) & 0xf) as usize];
    }
    product
}

/// Multiplies modulo `X^64 + X^4 + X^3 + X + 1`.
pub(crate) fn mul_binary64(lhs: u64, rhs: u64) -> u64 {
    let product = carryless_mul64(lhs, rhs);
    let high = (product >> 64) as u64;

    // Fold the high word by X^64 = 1 + X + X^3 + X^4. XOR the overflow
    // into `high` first so the final shifts fold both terms at once.
    let folded = high ^ (high >> 63) ^ (high >> 61) ^ (high >> 60);
    product as u64 ^ folded ^ (folded << 1) ^ (folded << 3) ^ (folded << 4)
}

/// Multiplies modulo `X^128 + X^7 + X^2 + X + 1`.
pub(crate) fn mul_binary128(lhs: u128, rhs: u128) -> u128 {
    let (a0, a1) = (lhs as u64, (lhs >> 64) as u64);
    let (b0, b1) = (rhs as u64, (rhs >> 64) as u64);

    // Karatsuba gives the X^64 cross term with one more carryless product.
    let low = carryless_mul64(a0, b0);
    let high = carryless_mul64(a1, b1);
    let cross = carryless_mul64(a0 ^ a1, b0 ^ b1) ^ low ^ high;
    let low = low ^ (cross << 64);
    let high = high ^ (cross >> 64);

    // Folding by X^128 = 1 + X + X^2 + X^7 leaves at most seven bits
    // of overflow, so the second fold cannot overflow again.
    let folded = high ^ (high >> 127) ^ (high >> 126) ^ (high >> 121);
    low ^ folded ^ (folded << 1) ^ (folded << 2) ^ (folded << 7)
}
