//! NEON multiplication by packed byte-subfield factors.

use super::{Tower8, Tower64, Tower128, TowerButterflies, TowerRadix4};
use core::arch::aarch64::*;

type V = uint8x16_t;

#[derive(Clone, Copy)]
pub(super) struct Map(V, V);

impl Map {
    #[inline]
    pub(super) fn new(maps: &TowerButterflies, x: Tower8) -> Self {
        let [lo, hi] = &maps.nibble[usize::from(x.to_bits())];
        // SAFETY: NEON is enabled. Both arrays contain exactly 16 bytes.
        unsafe { Self(vld1q_u8(lo.as_ptr()), vld1q_u8(hi.as_ptr())) }
    }

    fn is_zero(self) -> bool {
        // SAFETY: NEON is enabled. Product by one recovers the public factor.
        unsafe { vgetq_lane_u8::<1>(self.0) == 0 }
    }

    #[inline(always)]
    fn product(self, x: V) -> V {
        // SAFETY: NEON is enabled. TBL only selects register lanes.
        unsafe {
            let lo = vandq_u8(x, vdupq_n_u8(15));
            let hi = vshrq_n_u8::<4>(x);
            veorq_u8(vqtbl1q_u8(self.0, lo), vqtbl1q_u8(self.1, hi))
        }
    }

    /// Multiplies the low and high 64-bit halves by different factors.
    #[inline(always)]
    fn two(self, other: Self, x: V) -> V {
        // SAFETY: NEON is enabled. Bit four selects the second register.
        unsafe {
            let mask =
                vreinterpretq_u8_u64(vcombine_u64(vdup_n_u64(0), vdup_n_u64(0x1010101010101010)));
            let lo = vorrq_u8(vandq_u8(x, vdupq_n_u8(15)), mask);
            let hi = vorrq_u8(vshrq_n_u8::<4>(x), mask);
            veorq_u8(
                vqtbl2q_u8(uint8x16x2_t(self.0, other.0), lo),
                vqtbl2q_u8(uint8x16x2_t(self.1, other.1), hi),
            )
        }
    }
}

#[inline(always)]
fn pair<const INV: bool>(mut x: V, mut y: V, t: Map) -> (V, V) {
    // SAFETY: NEON arithmetic on initialized registers.
    unsafe {
        if INV {
            y = veorq_u8(x, y);
        }
        x = veorq_u8(x, t.product(y));
        if !INV {
            y = veorq_u8(x, y);
        }
        (x, y)
    }
}

/// Four 64-bit words. Unzip the parent outputs to align both child pairs.
#[inline(never)]
fn lanes<const INV: bool>(data: &mut [u8], factors: &[TowerRadix4]) {
    for (chunk, &TowerRadix4([p, q, r])) in data.as_chunks_mut::<32>().0.iter_mut().zip(factors) {
        let ptr = chunk.as_mut_ptr();
        // SAFETY: LD1/ST1 read or write one half of the 32-byte chunk.
        // LD2/ST2 span exactly that chunk. Each chunk starts at a u64
        // boundary because the original slice consists of Tower64 words.
        unsafe {
            if INV {
                let uint64x2x2_t(c, d) = vld2q_u64(ptr.cast());
                let b = veorq_u64(d, c);
                let a = veorq_u64(c, vreinterpretq_u64_u8(q.two(r, vreinterpretq_u8_u64(b))));
                let (x, y) = pair::<true>(
                    vreinterpretq_u8_u64(vzip1q_u64(a, b)),
                    vreinterpretq_u8_u64(vzip2q_u64(a, b)),
                    p,
                );
                vst1q_u8(ptr, x);
                vst1q_u8(ptr.add(16), y);
            } else {
                let (x, y) = pair::<false>(vld1q_u8(ptr), vld1q_u8(ptr.add(16)), p);
                let (x, y) = (vreinterpretq_u64_u8(x), vreinterpretq_u64_u8(y));
                let a = vuzp1q_u64(x, y);
                let b = vuzp2q_u64(x, y);
                let c = veorq_u64(a, vreinterpretq_u64_u8(q.two(r, vreinterpretq_u8_u64(b))));
                vst2q_u64(ptr.cast(), uint64x2x2_t(c, veorq_u64(b, c)));
            }
        }
    }
}

/// One block of four equal quarters, optionally skipping two zero factors.
#[inline(always)]
fn block<const INV: bool, const SKIP: bool>(chunk: &mut [u8], [p, q, r]: [Map; 3]) {
    assert!(chunk.len().is_multiple_of(64));
    let h = chunk.len() / 4;
    let ptr = chunk.as_mut_ptr();
    // SAFETY: The caller splits the data into chunks of 4*h bytes. The
    // quarter length h is a positive multiple of 16. Loads and stores
    // therefore stay inside each quarter. The four quarters are disjoint.
    unsafe {
        for j in (0..h).step_by(16) {
            let a = vld1q_u8(ptr.add(j));
            let b = vld1q_u8(ptr.add(j + h));
            let c = vld1q_u8(ptr.add(j + 2 * h));
            let d = vld1q_u8(ptr.add(j + 3 * h));
            let (x, y, z, w) = match (SKIP, INV) {
                (true, false) => {
                    let (z, w) = pair::<false>(veorq_u8(a, c), veorq_u8(b, d), r);
                    (a, veorq_u8(a, b), z, w)
                }
                (true, true) => {
                    let (c, d) = pair::<true>(c, d, r);
                    let b = veorq_u8(a, b);
                    (a, b, veorq_u8(a, c), veorq_u8(b, d))
                }
                (false, false) => {
                    let (a, c) = pair::<false>(a, c, p);
                    let (b, d) = pair::<false>(b, d, p);
                    let (x, y) = pair::<false>(a, b, q);
                    let (z, w) = pair::<false>(c, d, r);
                    (x, y, z, w)
                }
                (false, true) => {
                    let (a, b) = pair::<true>(a, b, q);
                    let (c, d) = pair::<true>(c, d, r);
                    let (x, z) = pair::<true>(a, c, p);
                    let (y, w) = pair::<true>(b, d, p);
                    (x, y, z, w)
                }
            };
            if !SKIP {
                vst1q_u8(ptr.add(j), x);
            }
            vst1q_u8(ptr.add(j + h), y);
            vst1q_u8(ptr.add(j + 2 * h), z);
            vst1q_u8(ptr.add(j + 3 * h), w);
        }
    }
}

#[inline(never)]
fn quarters<const INV: bool, const H: usize>(data: &mut [u8], factors: &[TowerRadix4], h: usize) {
    let h = if H == 0 { h } else { H };
    assert!(h >= 16 && h.is_multiple_of(16) && h <= data.len() / 4);
    let first = factors[0].0;
    let (data, factors) = if first[0].is_zero() && first[1].is_zero() {
        let (chunk, rest) = data.split_at_mut(4 * h);
        block::<INV, true>(chunk, first);
        (rest, &factors[1..])
    } else {
        (data, factors)
    };
    for (chunk, &TowerRadix4(t)) in data.chunks_exact_mut(4 * h).zip(factors) {
        block::<INV, false>(chunk, t);
    }
}

macro_rules! pass {
    ($field:ty,$name:ident) => {
        #[inline]
        pub(super) fn $name<const INV: bool>(values: &mut [$field], factors: &[TowerRadix4]) {
            // SAFETY: Tower64 and Tower128 are transparent wrappers of
            // u64 and u128. Every bit pattern is valid. The byte slice
            // covers the original unique borrow exactly and cannot escape.
            let data = unsafe {
                core::slice::from_raw_parts_mut(
                    values.as_mut_ptr().cast::<u8>(),
                    size_of_val(values),
                )
            };
            // Both counts are powers of two and there are at least four
            // words per factor triple. Each quarter has at least one word.
            let h = data.len() >> (2 + factors.len().trailing_zeros());
            match h {
                8 => lanes::<INV>(data, factors),
                16 => quarters::<INV, 16>(data, factors, h),
                32 => quarters::<INV, 32>(data, factors, h),
                64 => quarters::<INV, 64>(data, factors, h),
                128 => quarters::<INV, 128>(data, factors, h),
                256 => quarters::<INV, 256>(data, factors, h),
                512 => quarters::<INV, 512>(data, factors, h),
                1024 => quarters::<INV, 1024>(data, factors, h),
                _ => quarters::<INV, 0>(data, factors, h),
            }
        }
    };
}

pass!(Tower64, pass64);
pass!(Tower128, pass128);

/// The upper factor v exchanges the coordinates and contributes z*v on
/// the odd bytes. The constructor checks z*v = 1.
#[inline(always)]
fn correct<const MIX: bool>(x: V, low: V, v: Map) -> V {
    if !MIX {
        return low;
    }
    // SAFETY: NEON arithmetic on initialized registers.
    unsafe {
        let odd = vandq_u8(x, vreinterpretq_u8_u16(vdupq_n_u16(0xff00)));
        veorq_u8(low, veorq_u8(v.product(vrev16q_u8(x)), odd))
    }
}

#[inline]
pub(super) fn tail64<const INV: bool, const MIX: bool>(
    values: &mut [Tower64],
    factors: &[TowerRadix4],
    v: Map,
) {
    for (chunk, &TowerRadix4([_, l, r])) in values.as_chunks_mut::<4>().0.iter_mut().zip(factors) {
        let addr = chunk.as_mut_ptr().cast::<u64>();
        // SAFETY: Tower64 is transparent over u64. All words are valid.
        // LD2 and ST2 span precisely this uniquely borrowed four-word chunk.
        unsafe {
            let uint64x2x2_t(mut x, mut y) = vld2q_u64(addr);
            if INV {
                y = veorq_u64(x, y);
            }
            let b = vreinterpretq_u8_u64(y);
            x = veorq_u64(x, vreinterpretq_u64_u8(correct::<MIX>(b, l.two(r, b), v)));
            if !INV {
                y = veorq_u64(x, y);
            }
            vst2q_u64(addr, uint64x2x2_t(x, y));
        }
    }
}

#[inline]
pub(super) fn tail128<const INV: bool, const MIX: bool>(
    values: &mut [Tower128],
    factors: &[TowerRadix4],
    v: Map,
) {
    for (chunk, &TowerRadix4([_, l, r])) in values.as_chunks_mut::<4>().0.iter_mut().zip(factors) {
        for (pair, map) in chunk.as_chunks_mut::<2>().0.iter_mut().zip([l, r]) {
            let addr = pair.as_mut_ptr().cast::<u8>();
            // SAFETY: Tower128 is transparent over u128. All bit patterns
            // are valid. Each vector spans exactly one word of the pair.
            unsafe {
                let mut x = vld1q_u8(addr);
                let mut y = vld1q_u8(addr.add(16));
                if INV {
                    y = veorq_u8(x, y);
                }
                x = veorq_u8(x, correct::<MIX>(y, map.product(y), v));
                if !INV {
                    y = veorq_u8(x, y);
                }
                vst1q_u8(addr, x);
                vst1q_u8(addr.add(16), y);
            }
        }
    }
}
