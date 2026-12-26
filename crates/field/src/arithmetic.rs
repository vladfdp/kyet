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

/// Whether the target enables Apple AArch64 polynomial multiplication.
pub(crate) const PMULL: bool = cfg!(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon"
));

/// Forms the full carryless product of two 64-bit coefficient words.
#[inline]
#[allow(unsafe_code)]
fn carryless_mul64(lhs: u64, rhs: u64) -> u128 {
    #[cfg(target_arch = "aarch64")]
    if PMULL {
        // SAFETY: PMULL requires both AES and NEON for the entire target.
        return unsafe { core::arch::aarch64::vmull_p64(lhs, rhs) };
    }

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

/// Inserts zero coefficients at odd powers to square a polynomial limb.
#[inline]
pub(crate) fn square_limb(a: u64) -> u128 {
    if PMULL {
        return carryless_mul64(a, a);
    }

    fn spread(x: u32) -> u64 {
        let mut x = u64::from(x);
        x = (x | (x << 16)) & 0x0000_ffff_0000_ffff;
        x = (x | (x << 8)) & 0x00ff_00ff_00ff_00ff;
        x = (x | (x << 4)) & 0x0f0f_0f0f_0f0f_0f0f;
        x = (x | (x << 2)) & 0x3333_3333_3333_3333;
        (x | (x << 1)) & 0x5555_5555_5555_5555
    }
    u128::from(spread(a as u32)) | (u128::from(spread((a >> 32) as u32)) << 64)
}

/// Multiplies modulo `X^64 + X^4 + X^3 + X + 1`.
#[inline]
pub(crate) fn mul_binary64(lhs: u64, rhs: u64) -> u64 {
    reduce64(carryless_mul64(lhs, rhs))
}

/// Reduces a full polynomial product modulo the Binary64 polynomial.
#[inline]
pub(crate) fn reduce64(product: u128) -> u64 {
    let high = (product >> 64) as u64;
    if PMULL {
        // X^64 = 0x1b. Only the first fold can overflow the low word.
        let first = carryless_mul64(high, 0x1b);
        let second = carryless_mul64((first >> 64) as u64, 0x1b);
        return (product ^ first ^ second) as u64;
    }

    // Fold the high word by X^64 = 1 + X + X^3 + X^4. XOR the overflow
    // into `high` first so the final shifts fold both terms at once.
    let folded = high ^ (high >> 63) ^ (high >> 61) ^ (high >> 60);
    product as u64 ^ folded ^ (folded << 1) ^ (folded << 3) ^ (folded << 4)
}

/// Multiplies modulo `X^128 + X^7 + X^2 + X + 1`.
#[inline]
pub(crate) fn mul_binary128(lhs: u128, rhs: u128) -> u128 {
    let (a0, a1) = (lhs as u64, (lhs >> 64) as u64);
    let (b0, b1) = (rhs as u64, (rhs >> 64) as u64);

    // Karatsuba gives the X^64 cross term with one more carryless product.
    let low = carryless_mul64(a0, b0);
    let high = carryless_mul64(a1, b1);
    let cross = carryless_mul64(a0 ^ a1, b0 ^ b1) ^ low ^ high;
    reduce128(low, cross, high)
}

/// Squares modulo the Binary128 polynomial. Both cross terms cancel.
#[inline]
pub(crate) fn square_binary128(a: u128) -> u128 {
    reduce128(square_limb(a as u64), 0, square_limb((a >> 64) as u64))
}

/// Reduces `low + cross*t + high*t²` for `t = X^64` using Horner's method on PMULL.
#[inline]
#[allow(unsafe_code)]
fn reduce128(low: u128, cross: u128, high: u128) -> u128 {
    #[cfg(target_arch = "aarch64")]
    if PMULL {
        use core::arch::aarch64::{
            vdupq_n_p64, veorq_u64, vextq_u64, vmull_high_p64, vreinterpretq_p64_u64,
            vreinterpretq_p128_u64, vreinterpretq_u64_p128 as limbs,
        };

        // SAFETY: NEON and AES are enabled. Lane 1 holds the high limb on Apple AArch64.
        unsafe {
            // Swapping (l,h) gives h + l*t. Since t² = 0x87, XORing in
            // h*0x86 completes multiplication by t.
            let mul_t = |pair| {
                let correction = vmull_high_p64(vreinterpretq_p64_u64(pair), vdupq_n_p64(0x86));
                let swapped = vextq_u64::<1>(pair, pair);
                veorq_u64(swapped, limbs(correction))
            };
            let mid = veorq_u64(limbs(cross), mul_t(limbs(high)));
            return vreinterpretq_p128_u64(veorq_u64(limbs(low), mul_t(mid)));
        }
    }

    let low = low ^ (cross << 64);
    let high = high ^ (cross >> 64);

    // Folding by X^128 = 1 + X + X^2 + X^7 leaves at most seven bits
    // of overflow, so the second fold cannot overflow again.
    let folded = high ^ (high >> 127) ^ (high >> 126) ^ (high >> 121);
    low ^ folded ^ (folded << 1) ^ (folded << 2) ^ (folded << 7)
}

/// A running sum of [`crate::Binary64`] products with one final reduction.
///
/// Starting from [`Self::ZERO`], add any number of products in any order.
/// Addition is XOR, so each polynomial accumulator stays within 127 bits.
/// This variable-time accumulator requires no allocation.
#[derive(Clone, Copy, Debug, Default)]
pub struct Binary64ProductSum(u128);

impl Binary64ProductSum {
    /// An empty sum.
    pub const ZERO: Self = Self(0);

    /// Adds one product without reducing it.
    #[inline]
    pub fn add_product(&mut self, a: crate::Binary64, b: crate::Binary64) {
        self.0 ^= carryless_mul64(a.to_bits(), b.to_bits());
    }

    /// Adds `a[0] b[0] + a[1] b[1]` without reduction.
    ///
    /// Uses the low and high polynomial lanes on Apple AArch64 with AES
    /// and NEON. Other targets use the portable carryless multiplier.
    #[inline]
    #[allow(unsafe_code)]
    pub fn add_pair(&mut self, a: [crate::Binary64; 2], b: [crate::Binary64; 2]) {
        #[cfg(target_arch = "aarch64")]
        if PMULL {
            use core::arch::aarch64::{
                vmull_high_p64, vmull_p64, vreinterpretq_p64_u64, vreinterpretq_u64_p128,
            };
            // SAFETY: PMULL checks the target-wide AES and NEON features.
            // On little-endian Apple targets the second word is lane 1.
            unsafe {
                let lanes = |x: [crate::Binary64; 2]| {
                    let bits = u128::from(x[0].to_bits()) | (u128::from(x[1].to_bits()) << 64);
                    vreinterpretq_p64_u64(vreinterpretq_u64_p128(bits))
                };
                self.0 ^=
                    vmull_p64(a[0].to_bits(), b[0].to_bits()) ^ vmull_high_p64(lanes(a), lanes(b));
            }
            return;
        }
        self.add_product(a[0], b[0]);
        self.add_product(a[1], b[1]);
    }

    /// Reduces the accumulated polynomial modulo the Binary64 modulus.
    ///
    /// An empty sum gives zero.
    #[inline]
    pub fn finish(self) -> crate::Binary64 {
        crate::Binary64::from_bits(reduce64(self.0)).expect("all 64-bit words are valid")
    }
}

#[cfg(test)]
mod product_sum_tests {
    use crate::{Binary64 as B, Binary64ProductSum, Field};

    #[test]
    fn unreduced_pairs_and_singletons_agree_with_scalar_products() {
        let mut sum = Binary64ProductSum::ZERO;
        assert_eq!(sum.finish(), B::ZERO);
        let mut expected = B::ZERO;
        let mut seed = 0x7fbb_5156_81ea_02cau64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            B::from_bits(seed).unwrap()
        };
        for _ in 0..256 {
            let [a, b, c, d] = [next(), next(), next(), next()];
            sum.add_pair([a, b], [c, d]);
            expected += a * c + b * d;
            assert_eq!(sum.finish(), expected);
            sum.add_product(a, d);
            expected += a * d;
            assert_eq!(sum.finish(), expected);
        }
        let hi = B::from_bits(1 << 63).unwrap();
        sum.add_pair([hi, hi], [hi, hi]);
        assert_eq!(sum.finish(), expected);
    }
}
