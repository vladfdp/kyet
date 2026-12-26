//! M1-only polynomial products for the experimental block matrices.

use super::{
    Coefficients, DIFFERENCE, EXPANDED, SHARED, STAGED, UNDO, UNDO_DIFFERENCE, UNDO_EXPANDED,
    UNDO_STAGED,
};
use core::arch::aarch64::*;
use kyet_field::{Binary64 as F, Binary128 as G, Field};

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

// Rows in the output-difference basis are (A, Q, D, d).
// A = a + t*c + l*b + l*t*d, Q = b+t*d, D = c+(l+r)*b+(r+(l+r)*t)*d.
// The four natural outputs are A, A+Q, A+D, A+D+Q+d.
#[inline(always)]
fn quad<R: Ring, const MODE: usize>(
    [a, b, c, d]: [V; 4],
    [t, l, r, z, w, v]: [R::Multiplier; 6],
) -> [V; 4] {
    let (mul, red) = (R::mul, R::reduce);
    if MODE >= UNDO {
        let q = xor(a, b);
        let s = xor(c, d);
        let bottom = xor(q, s);
        let middle = xor(q, red(mul(bottom, t)));
        let p = mul(q, l);
        if MODE == UNDO_STAGED {
            let h = xor(a, red(p));
            let k = xor3(h, c, red(mul(s, r)));
            return [xor(h, red(mul(k, t))), middle, k, bottom];
        }
        let k = xor3(a, c, red(p + mul(s, r)));
        // Expand l*q+t*k directly in q,s or in q,q+s. Either removes
        // the dependency on reducing k at the cost of extra products.
        let left = match MODE {
            UNDO => xor(a, red(p + mul(k, t))),
            UNDO_EXPANDED => xor(a, red(mul(xor(a, c), t) + mul(q, z) + mul(s, w))),
            UNDO_DIFFERENCE => xor(a, red(mul(xor(a, c), t) + mul(q, z) + mul(bottom, w))),
            _ => unreachable!(),
        };
        [left, middle, k, bottom]
    } else if MODE == EXPANDED || MODE == DIFFERENCE {
        let p = mul(c, t);
        let delta = xor(c, red(mul(b, z) + mul(d, v)));
        let q = xor(b, red(mul(d, t)));
        let left = if MODE == EXPANDED {
            xor(a, red(p + mul(b, l) + mul(d, w)))
        } else {
            xor(a, red(p + mul(q, l)))
        };
        let right = xor(left, delta);
        [left, xor(left, q), right, xor3(right, q, d)]
    } else {
        let p = mul(c, t);
        let q = xor(b, red(mul(d, t)));
        let s = xor(q, d);
        let (left, right) = if MODE == SHARED {
            (xor(a, red(p + mul(q, l))), xor3(a, c, red(p + mul(s, r))))
        } else {
            debug_assert_eq!(MODE, STAGED);
            let h = xor(a, red(p));
            (xor(h, red(mul(q, l))), xor3(h, c, red(mul(s, r))))
        };
        [left, xor(left, q), right, xor(right, s)]
    }
}

fn factors<B: Field>(t: B, l: B, r: B, mode: usize) -> [B; 6] {
    let (mut z, mut w, mut v) = (B::ZERO, B::ZERO, B::ZERO);
    if mode == EXPANDED || mode == DIFFERENCE {
        z = l + r;
        v = r + z * t;
        if mode == EXPANDED {
            w = l * t;
        }
    }
    if mode == UNDO_EXPANDED || mode == UNDO_DIFFERENCE {
        z = l + t * (if mode == UNDO_EXPANDED { l } else { l + r });
        w = t * r;
    }
    [t, l, r, z, w, v]
}

#[derive(Clone, Copy)]
pub struct Map64<const N: usize>([u64; N]);

impl<const N: usize> Map64<N> {
    #[inline(always)]
    fn broadcast(&self) -> [V; 6] {
        core::array::from_fn(|i| duplicate(self.factor(i)))
    }
    #[inline(always)]
    fn factor(&self, i: usize) -> u64 {
        if i < N {
            self.0[i]
        } else if i == 2 {
            self.0[1] ^ F::CANTOR_BASIS[1].to_bits()
        } else {
            0
        }
    }
}

#[inline(always)]
fn blocks<F>(v: &mut [F]) -> [&mut [F]; 4] {
    let n = v.len() / 4;
    let (x, y) = v.split_at_mut(2 * n);
    let (a, b) = x.split_at_mut(n);
    let (c, d) = y.split_at_mut(n);
    [a, b, c, d]
}

impl<const N: usize> Coefficients<F> for Map64<N> {
    const COLUMNS: usize = N;
    fn new(t: F, l: F, r: F, mode: usize) -> Self {
        let terms = factors(t, l, r, mode);
        Self(core::array::from_fn(|i| terms[i].to_bits()))
    }

    #[inline(always)]
    fn apply<const MODE: usize, const U: usize>(&self, data: &mut [F]) {
        let [a, b, c, d] = blocks(data);
        let map = self.broadcast();
        if N == 2 && (self.0[0] | self.0[1]) == 0 {
            let r = F::CANTOR_BASIS[1];
            for (((w, x), y), z) in a.iter().zip(b).zip(c).zip(d) {
                if MODE >= UNDO {
                    *x += *w;
                    *z += *y;
                    *y += *w + *z * r;
                    *z += *x;
                    continue;
                }
                *z += *x;
                *x += *w;
                *y += *w + *z * r;
                *z += *y;
            }
            return;
        }
        let load = |x: &[F], i: usize| pack(x[i].to_bits(), x[i + 1].to_bits());
        let mut i = 0;
        while i < a.len() {
            let step = if U <= a.len() - i { U } else { 2 };
            for j in (i..i + step).step_by(2) {
                let output =
                    quad::<Pair64, MODE>([load(a, j), load(b, j), load(c, j), load(d, j)], map);
                for (dst, result) in [&mut *a, &mut *b, &mut *c, &mut *d].into_iter().zip(output) {
                    // SAFETY: register lanes represent two unsigned words.
                    let [x, y] = unsafe { core::mem::transmute::<V, [u64; 2]>(result) };
                    dst[j] = F::from_bits(x).unwrap();
                    dst[j + 1] = F::from_bits(y).unwrap();
                }
            }
            i += step;
        }
    }

    fn leaves<const MODE: usize>(data: &mut [F], maps: &[Self]) {
        let (chunks, last) = data.as_chunks_mut::<8>();
        for (v, m) in chunks.iter_mut().zip(maps.as_chunks::<2>().0) {
            let t = core::array::from_fn(|i| pack(m[0].factor(i), m[1].factor(i)));
            let load = |i: usize| pack(v[i].to_bits(), v[i + 4].to_bits());
            let y = quad::<Pair64, MODE>(core::array::from_fn(load), t);
            for (i, p) in y.into_iter().enumerate() {
                // SAFETY: register lanes represent two unsigned words.
                let [x, y] = unsafe { core::mem::transmute::<V, [u64; 2]>(p) };
                v[i] = F::from_bits(x).unwrap();
                v[i + 4] = F::from_bits(y).unwrap();
            }
        }
        if let [a, b, c, d] = last {
            let [t, l, r] =
                core::array::from_fn(|i| F::from_bits(maps.last().unwrap().factor(i)).unwrap());
            if MODE >= UNDO {
                *b += *a;
                *d += *c;
                *a += *b * l;
                *c += *d * r;
                *c += *a;
                *d += *b;
                *a += *c * t;
                *b += *d * t;
                return;
            }
            *a += *c * t;
            *b += *d * t;
            *c += *a;
            *d += *b;
            *a += *b * l;
            *b += *a;
            *c += *d * r;
            *d += *c;
        }
    }
}

#[derive(Clone, Copy)]
pub struct Map128<const N: usize>([[V; 2]; N]);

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

impl<const N: usize> Map128<N> {
    #[inline(always)]
    fn factors(&self) -> [[V; 2]; 6] {
        // The two child factors differ by the fixed second Cantor direction.
        const C: u128 = G::CANTOR_BASIS[1].to_bits();
        const H: u128 = C >> 64;
        const S: u128 = (C << 64) ^ H ^ (H << 1) ^ (H << 2) ^ (H << 7);
        core::array::from_fn(|i| {
            if i < N {
                self.0[i]
            } else if i == 2 {
                [
                    xor(self.0[1][0], pack(C as u64, S as u64)),
                    xor(self.0[1][1], pack(H as u64, (S >> 64) as u64)),
                ]
            } else {
                [duplicate(0); 2]
            }
        })
    }
}
impl<const N: usize> Coefficients<G> for Map128<N> {
    const COLUMNS: usize = N;
    fn new(t: G, l: G, r: G, mode: usize) -> Self {
        let terms = factors(t, l, r, mode);
        Self(core::array::from_fn(|i| {
            let v = terms[i];
            let shifted = v * G::from_bits(1 << 64).unwrap();
            // SAFETY: NEON is enabled. Both registers hold two polynomial limbs.
            unsafe {
                [
                    vzip1q_u64(words(v), words(shifted)),
                    vzip2q_u64(words(v), words(shifted)),
                ]
            }
        }))
    }
    #[inline(always)]
    fn apply<const MODE: usize, const U: usize>(&self, data: &mut [G]) {
        let [a, b, c, d] = blocks(data);
        let map = self.factors();
        if N == 2 && self.0.iter().flatten().all(|&x| element(x).is_zero()) {
            let r = G::CANTOR_BASIS[1];
            for (((w, x), y), z) in a.iter().zip(b).zip(c).zip(d) {
                if MODE >= UNDO {
                    *x += *w;
                    *z += *y;
                    *y += *w + *z * r;
                    *z += *x;
                    continue;
                }
                *z += *x;
                *x += *w;
                *y += *w + *z * r;
                *z += *y;
            }
            return;
        }
        let mut i = 0;
        while i < a.len() {
            let step = if U <= a.len() - i { U } else { 1 };
            for j in i..i + step {
                let [w, x, y, z] = quad::<Single128, MODE>(
                    [words(a[j]), words(b[j]), words(c[j]), words(d[j])],
                    map,
                );
                (a[j], b[j], c[j], d[j]) = (element(w), element(x), element(y), element(z));
            }
            i += step;
        }
    }

    fn leaves<const MODE: usize>(data: &mut [G], maps: &[Self]) {
        for ([a, b, c, d], map) in data.as_chunks_mut::<4>().0.iter_mut().zip(maps) {
            let [w, x, y, z] = quad::<Single128, MODE>(
                [words(*a), words(*b), words(*c), words(*d)],
                map.factors(),
            );
            (*a, *b, *c, *d) = (element(w), element(x), element(y), element(z));
        }
    }
}
