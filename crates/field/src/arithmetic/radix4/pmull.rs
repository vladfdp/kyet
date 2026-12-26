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

trait Ring {
    type Multiplier: Copy;

    /// Returns an unreduced sum and the addend still owed after reduction.
    fn begin(a: V, x: V, t: Self::Multiplier) -> (Wide, V);
    fn accumulate(p: Wide, x: V, t: Self::Multiplier) -> Wide;
    fn reduce(z: Wide) -> V;
}

struct Pair64;
impl Ring for Pair64 {
    type Multiplier = V;
    // Keep both packed addends together until the two products are reduced.
    #[inline(always)]
    fn begin(a: V, x: V, t: V) -> (Wide, V) {
        (Wide(low(x, t), high(x, t)), a)
    }
    #[inline(always)]
    fn accumulate(Wide(p, q): Wide, x: V, t: V) -> Wide {
        Wide(xor(p, low(x, t)), xor(q, high(x, t)))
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
            let x = vzip1q_u64(p, q);
            let k = vzip2q_u64(m, n);
            let correction = vqtbl1q_u8(vld1q_u8(TABLE.as_ptr()), vreinterpretq_u8_u64(k));
            xor3(x, vzip1q_u64(m, n), vreinterpretq_u64_u8(correction))
        }
    }
}

struct Single128;
impl Ring for Single128 {
    type Multiplier = [V; 2];
    #[inline(always)]
    fn accumulate(Wide(p, q): Wide, x: V, [u, v]: [V; 2]) -> Wide {
        Wide(
            xor3(p, low(x, u), high(x, u)),
            xor3(q, low(x, v), high(x, v)),
        )
    }
    // Include the shared addend once in the low column via EOR3.
    #[inline(always)]
    fn begin(a: V, x: V, t: [V; 2]) -> (Wide, V) {
        let zero = duplicate(0);
        (Self::accumulate(Wide(a, zero), x, t), zero)
    }
    #[inline(always)]
    fn reduce(Wide(p, q): Wide) -> V {
        // SAFETY: swapping 64-bit limbs is defined on this NEON target.
        unsafe { xor3(p, vextq_u64::<1>(q, q), high(q, duplicate(0x86))) }
    }
}

#[inline(always)]
fn quad<const INV: bool, R: Ring>([a, b, c, d]: [V; 4], [t, l, r]: [R::Multiplier; 3]) -> [V; 4] {
    let red = R::reduce;
    if INV {
        let q = xor(a, b);
        let s = xor(c, d);
        let bottom = xor(q, s);
        let (m, addend) = R::begin(q, bottom, t);
        let middle = xor(addend, red(m));
        let (p, extra) = R::begin(a, q, l);
        let k = xor3(extra, c, red(R::accumulate(p, s, r)));
        [xor(extra, red(R::accumulate(p, k, t))), middle, k, bottom]
    } else {
        let (p, extra) = R::begin(a, c, t);
        let (m, addend) = R::begin(b, d, t);
        let q = xor(addend, red(m));
        let s = xor(q, d);
        let left = xor(extra, red(R::accumulate(p, q, l)));
        let right = xor3(extra, c, red(R::accumulate(p, s, r)));
        [left, xor(left, q), right, xor(right, s)]
    }
}

// The parent and left factors vanish together. The first quarter is
// unchanged, and only the right child still needs a multiplication.
#[inline(always)]
fn zero<const INV: bool, R: Ring>([a, b, c, d]: [V; 4], shift: R::Multiplier) -> [V; 3] {
    let middle = xor(a, b);
    let u = xor(d, if INV { c } else { b });
    let (p, extra) = R::begin(a, u, shift);
    let right = xor3(c, extra, R::reduce(p));
    [middle, right, xor(u, if INV { middle } else { right })]
}

#[inline(always)]
fn pair(x: [F; 2]) -> V {
    pack(x[0].to_bits(), x[1].to_bits())
}

#[inline(never)]
fn zero64<const INV: bool>([a, b, c, d]: [&mut [F]; 4], shift: V) {
    // The dispatcher handles odd column counts with the scalar kernel.
    let [a, b, c, d] = [a, b, c, d].map(|s| s.as_chunks_mut::<2>().0);
    for (((w, x), y), z) in a.iter().zip(b).zip(c).zip(d) {
        let [u, v, t] = zero::<INV, Pair64>([pair(*w), pair(*x), pair(*y), pair(*z)], shift);
        *x = unpack(u);
        *y = unpack(v);
        *z = unpack(t);
    }
}

#[inline(never)]
fn zero128<const INV: bool>([a, b, c, d]: [&mut [G]; 4], shift: [V; 2]) {
    for (((w, x), y), z) in a.iter().zip(b).zip(c).zip(d) {
        let [u, v, t] = zero::<INV, Single128>([words(*w), words(*x), words(*y), words(*z)], shift);
        *x = element(u);
        *y = element(v);
        *z = element(t);
    }
}

#[inline(always)]
fn unpack(x: V) -> [F; 2] {
    // SAFETY: two consecutive little-endian lanes are valid u64s.
    unsafe { core::mem::transmute::<V, [u64; 2]>(x) }.map(|word| F::from_bits(word).unwrap())
}

// Constant-size quarters let LLVM unroll the innermost butterfly loops.
// The two directions and both fields share the same disjoint slice layout.
#[inline]
fn blocks<T: Copy, P: Copy>(
    data: &mut [T],
    maps: &[P],
    h: usize,
    apply: impl Fn([&mut [T]; 4], P),
) {
    #[inline(never)]
    fn short<const H: usize, T: Copy, P: Copy>(
        data: &mut [T],
        maps: &[P],
        apply: impl Fn([&mut [T]; 4], P),
    ) {
        let groups = data.as_chunks_mut::<H>().0.as_chunks_mut::<4>().0;
        for ([a, b, c, d], &factors) in groups.iter_mut().zip(maps) {
            apply([a, b, c, d], factors);
        }
    }
    match h {
        1 => short::<1, _, _>(data, maps, apply),
        4 => short::<4, _, _>(data, maps, apply),
        16 => short::<16, _, _>(data, maps, apply),
        _ => {
            for (block, &factors) in data.chunks_exact_mut(4 * h).zip(maps) {
                apply(quarters(block), factors);
            }
        }
    }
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
    blocks(data, maps, h, |cols, [t, l]| {
        apply64::<INV>(cols, [t + p, l + q], shift)
    });
}

#[inline]
pub(super) fn stripe64<const INV: bool>(lanes: [&mut [F]; 4], factors: [F; 2], delta: F) {
    apply64::<INV>(lanes, factors, duplicate(delta.to_bits()));
}

#[inline(always)]
fn apply64<const INV: bool>([a, b, c, d]: [&mut [F]; 4], [t, l]: [F; 2], shift: V) {
    if a.len() > 16 && t.is_zero() && l.is_zero() {
        zero64::<INV>([a, b, c, d], shift);
        return;
    }
    let t = duplicate(t.to_bits());
    let l = duplicate(l.to_bits());
    let mult = [t, l, xor(l, shift)];
    let [a, b, c, d] = [a, b, c, d].map(|s| s.as_chunks_mut::<2>().0);
    for (((w, x), y), z) in a.iter_mut().zip(b).zip(c).zip(d) {
        let input = [pair(*w), pair(*x), pair(*y), pair(*z)];
        // Mapping unpack over the array can leave an out-of-line copy
        // of all four vectors in the inner loop under fat LTO.
        let [a0, b0, c0, d0] = quad::<INV, Pair64>(input, mult);
        *w = unpack(a0);
        *x = unpack(b0);
        *y = unpack(c0);
        *z = unpack(d0);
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
    blocks(data, maps, h, |cols, [t, l]| {
        apply128::<INV>(cols, [t + p, l + q], shift)
    });
}

#[inline]
pub(super) fn stripe128<const INV: bool>(lanes: [&mut [G]; 4], factors: [G; 2], delta: G) {
    apply128::<INV>(lanes, factors, columns(delta));
}

#[inline(always)]
fn apply128<const INV: bool>([a, b, c, d]: [&mut [G]; 4], [t, l]: [G; 2], shift: [V; 2]) {
    if a.len() > 16 && t.is_zero() && l.is_zero() {
        zero128::<INV>([a, b, c, d], shift);
        return;
    }
    let t = columns(t);
    let l = columns(l);
    evaluate::<INV>([a, b, c, d], t, l, shift)
}

#[inline(always)]
fn evaluate<const INV: bool>([a, b, c, d]: [&mut [G]; 4], t: [V; 2], l: [V; 2], shift: [V; 2]) {
    let mult = [t, l, [xor(l[0], shift[0]), xor(l[1], shift[1])]];
    for (((w, x), y), z) in a.iter_mut().zip(b).zip(c).zip(d) {
        let input = [*w, *x, *y, *z].map(words);
        [*w, *x, *y, *z] = quad::<INV, Single128>(input, mult).map(element);
    }
}

// Each factor and its X^64 multiple are transposed into two PMULL columns.
// Each original limb occupies the first lane of its column.
impl super::Radix4Field for G {
    /// Two columns per factor, packed for the two PMULL lanes.
    type Pair = [[V; 2]; 2];

    #[inline]
    fn pack_pair(factors: [G; 2]) -> Self::Pair {
        factors.map(columns)
    }
    #[inline]
    fn unpack_pair(pair: Self::Pair) -> [G; 2] {
        pair.map(|[lo, hi]| {
            G::from_bits(
                (element(lo).to_bits() & u128::from(u64::MAX)) | (element(hi).to_bits() << 64),
            )
            .unwrap()
        })
    }
    #[inline]
    fn radix4_forward_prepared(data: &mut [G], maps: &[Self::Pair], offset: [G; 2], delta: G) {
        prepared::<false>(data, maps, offset, delta);
    }
    #[inline]
    fn radix4_inverse_prepared(data: &mut [G], maps: &[Self::Pair], offset: [G; 2], delta: G) {
        prepared::<true>(data, maps, offset, delta);
    }
}

#[inline]
fn prepared<const INV: bool>(data: &mut [G], maps: &[[[V; 2]; 2]], offset: [G; 2], delta: G) {
    assert!(!maps.is_empty() && data.len().is_multiple_of(4 * maps.len()));
    if data.is_empty() {
        return;
    }
    let h = data.len() / maps.len() / 4;
    let [p, q] = offset.map(columns);
    let shift = columns(delta);
    let merge = |x: [V; 2], y: [V; 2]| [xor(x[0], y[0]), xor(x[1], y[1])];
    if h == 1 {
        for (x, &[t, l]) in data.as_chunks_mut::<4>().0.iter_mut().zip(maps) {
            let t = merge(t, p);
            let l = merge(l, q);
            let f = [t, l, merge(l, shift)];
            *x = quad::<INV, Single128>(x.map(words), f).map(element);
        }
        return;
    }
    blocks(data, maps, h, |cols, [t, l]| {
        let t = merge(t, p);
        let l = merge(l, q);
        if cols[0].len() > 16
            && element(t[0]).is_zero()
            && element(t[1]).is_zero()
            && element(l[0]).is_zero()
            && element(l[1]).is_zero()
        {
            zero128::<INV>(cols, shift);
        } else {
            evaluate::<INV>(cols, t, l, shift);
        }
    });
}
