//! Keep products unreduced until both consumers have added their terms.
//!
//! The binary64 path processes two quartets per register. Binary128 uses
//! the two limbs of one input with the factor and X^64 times the factor.

use super::quarters;
use crate::{Binary64 as F, Binary128 as G, Field};
use core::arch::aarch64::*;

type V = uint64x2_t;

#[inline(always)]
fn xor(x: V, y: V) -> V {
    // SAFETY: this module is compiled only for NEON targets.
    unsafe { veorq_u64(x, y) }
}
#[inline(always)]
fn xor3(x: V, y: V, z: V) -> V {
    #[cfg(target_feature = "sha3")]
    // SAFETY: SHA3 enabled at compile time.
    unsafe {
        veor3q_u64(x, y, z)
    }
    #[cfg(not(target_feature = "sha3"))]
    xor(x, xor(y, z))
}
#[inline(always)]
fn low(x: V, y: V) -> V {
    // SAFETY: NEON and AES are enabled by the module gate.
    unsafe { vreinterpretq_u64_p128(vmull_p64(vgetq_lane_u64::<0>(x), vgetq_lane_u64::<0>(y))) }
}
#[inline(always)]
fn high(x: V, y: V) -> V {
    // SAFETY: NEON and AES are enabled by the module gate.
    unsafe {
        vreinterpretq_u64_p128(vmull_high_p64(
            vreinterpretq_p64_u64(x),
            vreinterpretq_p64_u64(y),
        ))
    }
}
#[inline(always)]
fn duplicate(x: u64) -> V {
    // SAFETY: NEON is enabled.
    unsafe { vdupq_n_u64(x) }
}
#[inline(always)]
fn pack(a: u64, b: u64) -> V {
    // SAFETY: two consecutive 64-bit lanes, all bit patterns valid.
    unsafe { core::mem::transmute::<[u64; 2], V>([a, b]) }
}

/// A full product or sum of products with just one reduction on extraction.
#[derive(Clone, Copy)]
struct Wide(V, V);
impl core::ops::Add for Wide {
    type Output = Self;
    #[inline(always)]
    fn add(self, other: Self) -> Self {
        Self(xor(self.0, other.0), xor(self.1, other.1))
    }
}

trait Ring {
    type Multiplier: Copy;
    fn mul(x: V, t: Self::Multiplier) -> Wide;
    fn reduce(z: Wide) -> V;
}

struct Pair64;
impl Ring for Pair64 {
    type Multiplier = V;
    #[inline(always)]
    fn mul(x: V, t: V) -> Wide {
        Wide(low(x, t), high(x, t))
    }
    #[inline(always)]
    fn reduce(Wide(p, q): Wide) -> V {
        const TABLE: [u8; 16] = {
            let mut tab = [0; 16];
            let mut i = 0;
            while i < 16 {
                let v = i as u8;
                tab[i] = v ^ (v << 1) ^ (v << 3) ^ (v << 4);
                i += 1;
            }
            tab
        };
        // SAFETY: TBL uses only the 16 bytes loaded from TABLE.
        unsafe {
            let c = duplicate(0x1b);
            let (m, n) = (high(p, c), high(q, c));
            let x = vzip1q_u64(xor(p, m), xor(q, n));
            let k = vzip2q_u64(m, n);
            let correction = vqtbl1q_u8(vld1q_u8(TABLE.as_ptr()), vreinterpretq_u8_u64(k));
            xor(x, vreinterpretq_u64_u8(correction))
        }
    }
}

struct Single128;
impl Ring for Single128 {
    type Multiplier = [V; 2];
    #[inline(always)]
    fn mul(x: V, [u, v]: [V; 2]) -> Wide {
        let dot = |y| xor(low(x, y), high(x, y));
        Wide(dot(u), dot(v))
    }
    #[inline(always)]
    fn reduce(Wide(p, q): Wide) -> V {
        // SAFETY: swapping 64-bit limbs is defined on this NEON target.
        unsafe { xor3(p, vextq_u64::<1>(q, q), high(q, duplicate(0x86))) }
    }
}

#[inline(always)]
fn quad<const INV: bool, R: Ring>([a, b, c, d]: [V; 4], [t, l, r]: [R::Multiplier; 3]) -> [V; 4] {
    let (mul, red) = (R::mul, R::reduce);
    if INV {
        let q = xor(a, b);
        let s = xor(c, d);
        let bottom = xor(q, s);
        let middle = xor(q, red(mul(bottom, t)));
        let p = mul(q, l);
        let k = xor3(a, c, red(p + mul(s, r)));
        [xor(a, red(p + mul(k, t))), middle, k, bottom]
    } else {
        let p = mul(c, t);
        let q = xor(b, red(mul(d, t)));
        let s = xor(q, d);
        let left = xor(a, red(p + mul(q, l)));
        let right = xor3(a, c, red(p + mul(s, r)));
        [left, xor(left, q), right, xor(right, s)]
    }
}

// Skip the three vanishing products at the zero parent and left child.
#[inline(always)]
fn zero<const INV: bool, T: Field>([a, b, c, d]: [&mut [T]; 4], r: T) {
    for (((w, x), y), z) in a.iter().zip(b).zip(c).zip(d) {
        if INV {
            *x += *w;
            *z += *y;
            *y += *w + *z * r;
            *z += *x;
        } else {
            *z += *x;
            *x += *w;
            *y += *w + *z * r;
            *z += *y;
        }
    }
}

#[inline(always)]
fn unpack(x: V) -> [F; 2] {
    // SAFETY: two consecutive little-endian lanes are valid u64s.
    unsafe { core::mem::transmute::<V, [u64; 2]>(x) }.map(|word| F::from_bits(word).unwrap())
}

/// Two independent columns, or two consecutive length-four blocks.
#[inline]
pub(super) fn packed64<const INV: bool>(
    data: &mut [F],
    maps: &[[F; 2]],
    [p, q]: [F; 2],
    delta: F,
    h: usize,
) {
    let shift = duplicate(delta.to_bits());
    if h == 1 {
        for (v, &[[t, l], [u, k]]) in data
            .as_chunks_mut::<8>()
            .0
            .iter_mut()
            .zip(maps.as_chunks::<2>().0)
        {
            let t = xor(pack(t.to_bits(), u.to_bits()), duplicate(p.to_bits()));
            let l = xor(pack(l.to_bits(), k.to_bits()), duplicate(q.to_bits()));
            let x = core::array::from_fn(|i| pack(v[i].to_bits(), v[i + 4].to_bits()));
            for (i, pair) in quad::<INV, Pair64>(x, [t, l, xor(l, shift)])
                .into_iter()
                .enumerate()
            {
                [v[i], v[i + 4]] = unpack(pair);
            }
        }
        return;
    }
    for (block, &factors) in data.chunks_exact_mut(4 * h).zip(maps) {
        let [t, l] = factors;
        apply64::<INV>(quarters(block), [t + p, l + q], delta, shift);
    }
}

#[inline]
pub(super) fn stripe64<const INV: bool>(lanes: [&mut [F]; 4], factors: [F; 2], delta: F) {
    apply64::<INV>(lanes, factors, delta, duplicate(delta.to_bits()));
}

#[inline(always)]
fn apply64<const INV: bool>([a, b, c, d]: [&mut [F]; 4], [t, l]: [F; 2], delta: F, shift: V) {
    if t.is_zero() && l.is_zero() {
        zero::<INV, _>([a, b, c, d], delta);
        return;
    }
    let t = duplicate(t.to_bits());
    let l = duplicate(l.to_bits());
    let mult = [t, l, xor(l, shift)];
    let [a, b, c, d] = [a, b, c, d].map(|s| s.as_chunks_mut::<2>().0);
    for (((w, x), y), z) in a.iter_mut().zip(b).zip(c).zip(d) {
        let load = |s: [F; 2]| pack(s[0].to_bits(), s[1].to_bits());
        let input = [*w, *x, *y, *z].map(load);
        [*w, *x, *y, *z] = quad::<INV, Pair64>(input, mult).map(unpack);
    }
}

#[inline(always)]
fn words(x: G) -> V {
    // SAFETY: all bit patterns represent valid polynomial lanes.
    unsafe { vreinterpretq_u64_p128(x.to_bits()) }
}

#[inline(always)]
fn element(x: V) -> G {
    // SAFETY: both limbs are valid, little-endian polynomial coefficients.
    G::from_bits(unsafe { vreinterpretq_p128_u64(x) }).unwrap()
}

#[inline(always)]
fn columns(f: G) -> [V; 2] {
    let t = words(f);
    // SAFETY: the two lanes are polynomial limbs on Apple AArch64.
    // X^128 = 0x87, so multiplying by X^64 needs just one fold.
    unsafe {
        let top = high(t, duplicate(0x87));
        let shifted = xor(top, vextq_u64::<1>(duplicate(0), t));
        [vzip1q_u64(t, shifted), vzip2q_u64(t, shifted)]
    }
}

/// Compute a shifted column once per multiplier and reuse it across the block.
#[inline]
pub(super) fn packed128<const INV: bool>(
    data: &mut [G],
    maps: &[[G; 2]],
    [p, q]: [G; 2],
    delta: G,
    h: usize,
) {
    let shift = columns(delta);
    for (block, &factors) in data.chunks_exact_mut(4 * h).zip(maps) {
        let [t, l] = factors;
        apply128::<INV>(quarters(block), [t + p, l + q], delta, shift);
    }
}

#[inline]
pub(super) fn stripe128<const INV: bool>(lanes: [&mut [G]; 4], factors: [G; 2], delta: G) {
    apply128::<INV>(lanes, factors, delta, columns(delta));
}

#[inline(always)]
fn apply128<const INV: bool>([a, b, c, d]: [&mut [G]; 4], [t, l]: [G; 2], delta: G, shift: [V; 2]) {
    if t.is_zero() && l.is_zero() {
        zero::<INV, _>([a, b, c, d], delta);
        return;
    }
    let t = columns(t);
    let l = columns(l);
    let mult = [t, l, [xor(l[0], shift[0]), xor(l[1], shift[1])]];
    for (((w, x), y), z) in a.iter_mut().zip(b).zip(c).zip(d) {
        let input = [*w, *x, *y, *z].map(words);
        [*w, *x, *y, *z] = quad::<INV, Single128>(input, mult).map(element);
    }
}
