//! Polynomial limbs shared by the standalone Apple NEON experiments.

use core::arch::aarch64::*;

/// Two polynomial limbs in low-to-high order.
pub(crate) type V = uint64x2_t;

/// Packs the low and high polynomial limbs into one register.
#[inline(always)]
pub(crate) fn lanes(a: u64, b: u64) -> V {
    // SAFETY: NEON is enabled, both halves are initialized.
    unsafe { vcombine_u64(vcreate_u64(a), vcreate_u64(b)) }
}

/// Returns the register-wise binary sum.
#[inline(always)]
pub(crate) fn xor(a: V, b: V) -> V {
    // SAFETY: NEON is enabled.
    unsafe { veorq_u64(a, b) }
}

/// Returns a three-register sum, using EOR3 where available.
#[inline(always)]
pub(crate) fn xor3(a: V, b: V, c: V) -> V {
    #[cfg(target_feature = "sha3")]
    // SAFETY: SHA3 is enabled at compile time.
    unsafe {
        veor3q_u64(a, b, c)
    }
    #[cfg(not(target_feature = "sha3"))]
    xor(a, xor(b, c))
}

/// Returns the carry-less product of the high limbs.
#[inline(always)]
pub(crate) fn high(x: V, t: V) -> V {
    // SAFETY: the example is gated on NEON and AES.
    unsafe {
        vreinterpretq_u64_p128(vmull_high_p64(
            vreinterpretq_p64_u64(x),
            vreinterpretq_p64_u64(t),
        ))
    }
}

/// Returns the carry-less product of the low limbs.
#[inline(always)]
pub(crate) fn low(x: V, t: V) -> V {
    // SAFETY: the example is gated on NEON and AES.
    unsafe { vreinterpretq_u64_p128(vmull_p64(vgetq_lane_u64::<0>(x), vgetq_lane_u64::<0>(t))) }
}

/// Returns both low limbs in input order.
#[inline(always)]
pub(crate) fn zip(a: V, b: V) -> V {
    // SAFETY: NEON is enabled.
    unsafe { vzip1q_u64(a, b) }
}

/// Returns both high limbs in input order.
#[inline(always)]
pub(crate) fn zip_high(a: V, b: V) -> V {
    // SAFETY: NEON is enabled.
    unsafe { vzip2q_u64(a, b) }
}

/// Exchanges the two polynomial limbs.
#[inline(always)]
pub(crate) fn swap(x: V) -> V {
    // SAFETY: NEON is enabled.
    unsafe { vextq_u64::<1>(x, x) }
}

// Each input is a polynomial of degree <128. One fold by 0x1b leaves
// a nibble above bit 63, so one register lookup gives both corrections.
/// Reduces two 128-bit polynomials modulo the Binary64 modulus.
#[inline(always)]
pub(crate) fn residues([p, q]: [V; 2]) -> V {
    const CORRECTION: [u8; 16] = {
        let mut row = [0; 16];
        let mut i = 0;
        while i < 16 {
            let x = i as u8;
            row[i] = x ^ (x << 1) ^ (x << 3) ^ (x << 4);
            i += 1;
        }
        row
    };
    let c = lanes(0, 0x1b);
    let (u, v) = (high(p, c), high(q, c));
    // SAFETY: NEON is enabled. The constant table has 16 bytes.
    let last = unsafe {
        let k = vreinterpretq_u8_u64(zip_high(u, v));
        vreinterpretq_u64_u8(vqtbl1q_u8(vld1q_u8(CORRECTION.as_ptr()), k))
    };
    xor3(zip(p, q), zip(u, v), last)
}
