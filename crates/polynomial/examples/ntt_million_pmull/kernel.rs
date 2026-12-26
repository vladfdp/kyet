//! Direct PMULL kernels for unshifted Cantor plans. The caller selects an
//! arithmetic family at plan construction and a traversal when executing.

use core::arch::aarch64::*;
#[path = "blocks.rs"]
mod blocks;
use kyet_field::{Binary64 as F, Binary128 as G, Field};

type V = uint64x2_t;
type Words = [u64; 2];
type Factor = [V; 2];
type Triple = [Factor; 3];
type Product = [V; 2];

#[inline(always)]
fn reg(x: Words) -> V {
    // SAFETY: NEON uses two consecutive little-endian words.
    unsafe { core::mem::transmute(x) }
}
#[inline(always)]
fn words(x: V) -> Words {
    // SAFETY: every pair of words is valid.
    unsafe { core::mem::transmute(x) }
}
#[inline(always)]
fn xor(a: V, b: V) -> V {
    // SAFETY: this module requires NEON.
    unsafe { veorq_u64(a, b) }
}
#[inline(always)]
fn xor3(a: V, b: V, c: V) -> V {
    #[cfg(target_feature = "sha3")]
    // SAFETY: SHA3 is enabled for EOR3.
    unsafe {
        veor3q_u64(a, b, c)
    }
    #[cfg(not(target_feature = "sha3"))]
    xor(a, xor(b, c))
}
#[inline(always)]
fn low(a: V, b: V) -> V {
    // SAFETY: the module gate requires AES and NEON.
    unsafe { vreinterpretq_u64_p128(vmull_p64(vgetq_lane_u64::<0>(a), vgetq_lane_u64::<0>(b))) }
}
#[inline(always)]
fn high(a: V, b: V) -> V {
    // SAFETY: the module gate requires AES and NEON.
    unsafe {
        vreinterpretq_u64_p128(vmull_high_p64(
            vreinterpretq_p64_u64(a),
            vreinterpretq_p64_u64(b),
        ))
    }
}
#[inline(always)]
fn zip(a: V, b: V) -> V {
    // SAFETY: NEON operates on initialized registers.
    unsafe { vzip1q_u64(a, b) }
}
#[inline(always)]
fn top(a: V, b: V) -> V {
    // SAFETY: NEON operates on initialized registers.
    unsafe { vzip2q_u64(a, b) }
}
#[inline(always)]
fn flip(a: V) -> V {
    // SAFETY: NEON operates on initialized registers.
    unsafe { vextq_u64::<1>(a, a) }
}
#[inline(always)]
fn dup(a: u64) -> V {
    reg([a, a])
}
#[inline(always)]
fn add([a, b]: Product, [c, d]: Product) -> Product {
    [xor(a, c), xor(b, d)]
}

const fn correction(mont: bool) -> [u8; 16] {
    let mut tab = [0; 16];
    let mut i = 0;
    while i < 16 {
        let v = i as u8;
        let p = v ^ (v << 1) ^ (v << 3) ^ (v << 4);
        tab[i] = if mont { p >> 4 } else { p };
        i += 1;
    }
    tab
}
#[inline(always)]
fn lookup<const MONT: bool>(x: V) -> V {
    let tab = correction(MONT);
    // SAFETY: TBL selects only register lanes. All 16 bytes are initialized.
    unsafe { vreinterpretq_u64_u8(vqtbl1q_u8(vld1q_u8(tab.as_ptr()), vreinterpretq_u8_u64(x))) }
}

trait Ops {
    const NARROW: bool;
    fn tw(&self, j: usize) -> Triple;
    fn adjacent(&self, j: usize) -> Triple;
    fn mul(x: V, f: Factor) -> Product;
    fn fold(p: Product) -> V;
    #[inline(always)]
    fn fused(input: [V; 4], maps: Triple) -> [V; 4] {
        Self::delayed(input, maps)
    }
    // Both child butterflies consume the parent product c*p. Keep
    // both unreduced limbs until the final sum in each branch.
    #[inline(always)]
    fn delayed([a, b, c, d]: [V; 4], [p, q, r]: Triple) -> [V; 4] {
        let u = Self::mul(c, p);
        let b = xor(b, Self::fold(Self::mul(d, p)));
        let d = xor(b, d);
        let x = xor(a, Self::fold(add(u, Self::mul(b, q))));
        let z = xor3(a, c, Self::fold(add(u, Self::mul(d, r))));
        [x, xor(x, b), z, xor(z, d)]
    }
}

struct Narrow<'a, const K: usize>(&'a Plan64);
struct Wide<'a, const K: usize>(&'a Plan128);

#[inline(always)]
fn combine(t: Factor, l: Factor, d: Factor) -> Triple {
    [t, l, add(l, d)]
}

impl<const K: usize> Ops for Narrow<'_, K> {
    const NARROW: bool = true;
    #[inline(always)]
    fn tw(&self, j: usize) -> Triple {
        let [a, b] = self.0.first[j];
        let [c, d] = if K == 2 || K == 3 {
            self.0.second[j]
        } else {
            [0, 0]
        };
        combine([dup(a), dup(c)], [dup(b), dup(d)], self.0.delta)
    }
    #[inline(always)]
    fn adjacent(&self, j: usize) -> Triple {
        // Distinct twiddles in the two lanes of final four-word blocks.
        if K >= 4 && j.is_multiple_of(2) {
            let t = reg(self.0.second[j]);
            let l = reg(self.0.second[j + 1]);
            return combine([t, dup(0)], [l, dup(0)], self.0.delta);
        }
        let [a, b] = self.0.first[j..j + 2].as_chunks::<2>().0[0].map(reg);
        let [c, d] = if K == 2 || K == 3 {
            self.0.second[j..j + 2].as_chunks::<2>().0[0].map(reg)
        } else {
            [dup(0); 2]
        };
        combine([zip(a, b), zip(c, d)], [top(a, b), top(c, d)], self.0.delta)
    }
    #[inline(always)]
    fn mul(x: V, [t, s]: Factor) -> Product {
        let (a, b) = (low(x, t), high(x, t));
        if K == 2 || K == 3 {
            [zip(a, b), top(low(x, s), high(x, s))]
        } else {
            [a, b]
        }
    }
    #[inline(always)]
    fn fold([p, q]: Product) -> V {
        let c = dup(0x1b);
        match K {
            0 | 1 => {
                let (u, v) = (high(p, c), high(q, c));
                if K == 0 {
                    xor3(zip(p, q), zip(u, v), lookup::<false>(top(u, v)))
                } else {
                    zip(xor3(p, u, high(u, c)), xor3(q, v, high(v, c)))
                }
            }
            4 => {
                let (u, v) = (high(p, c), high(q, c));
                xor(zip(xor(p, u), xor(q, v)), lookup::<false>(top(u, v)))
            }
            5 => {
                let (u, v) = (high(p, c), high(q, c));
                xor3(zip(p, q), zip(u, v), zip(high(u, c), high(v, c)))
            }
            2 => {
                // SAFETY: NEON is enabled. Montgomery correction is lane-local.
                let k = unsafe { vshrq_n_u64::<60>(p) };
                xor3(p, q, lookup::<true>(k))
            }
            3 => xor(p, zip(low(q, c), high(q, c))),
            _ => unreachable!(),
        }
    }
}

#[inline(always)]
fn columns(t: V) -> Factor {
    let s = xor(high(t, dup(0x86)), flip(t));
    // X^64 t has low word 0x87*t_hi mod X^64, high word t_lo + carry.
    [zip(t, s), top(t, s)]
}

impl<const K: usize> Ops for Wide<'_, K> {
    const NARROW: bool = false;
    #[inline(always)]
    fn tw(&self, j: usize) -> Triple {
        if K == 4 {
            let [t, l] = self.0.first[2 * j];
            let [u, v] = self.0.first[2 * j + 1];
            return combine([t, u], [l, v], self.0.delta);
        }
        let [t, l] = self.0.first[j];
        if K == 0 {
            let [u, v] = self.0.second[j];
            combine([t, u], [l, v], self.0.delta)
        } else if K == 1 || K == 5 {
            combine(columns(t), columns(l), self.0.delta)
        } else {
            combine([t, xor(t, flip(t))], [l, xor(l, flip(l))], self.0.delta)
        }
    }
    #[inline(always)]
    fn adjacent(&self, _: usize) -> Triple {
        unreachable!()
    }
    #[inline(always)]
    fn mul(x: V, [t, s]: Factor) -> Product {
        if !matches!(K, 2 | 3) {
            [xor(low(x, t), high(x, t)), xor(low(x, s), high(x, s))]
        } else {
            let p = low(x, t);
            let q = high(x, t);
            let mid = if K == 2 {
                xor3(p, q, low(xor(x, flip(x)), s))
            } else {
                xor(low(x, flip(t)), high(x, flip(t)))
            };
            [p, xor3(flip(q), high(q, dup(0x86)), mid)]
        }
    }
    #[inline(always)]
    fn fold([p, q]: Product) -> V {
        xor3(p, flip(q), high(q, dup(0x86)))
    }
    #[inline(always)]
    fn fused([a, b, c, d]: [V; 4], [p, q, r]: Triple) -> [V; 4] {
        if K >= 4 {
            // Include the low addend in the first two partial products.
            // Each later accumulation can use a single EOR3 per column.
            let accum = |x: V, [u, v]: Factor, [lo, hi]: Product| {
                [
                    xor3(lo, low(x, u), high(x, u)),
                    xor3(hi, low(x, v), high(x, v)),
                ]
            };
            let u = accum(c, p, [a, dup(0)]);
            let b = Self::fold(accum(d, p, [b, dup(0)]));
            let d = xor(b, d);
            let x = Self::fold(accum(b, q, u));
            let z = xor(c, Self::fold(accum(d, r, u)));
            return [x, xor(x, b), z, xor(z, d)];
        }
        Self::delayed([a, b, c, d], [p, q, r])
    }
}

/// Construction choice for a fixed-size plan.
#[derive(Clone, Copy, Debug)]
pub struct Schedule {
    /// 0 table/columns, 1 PMULL/runtime columns, 2 Montgomery/Karatsuba,
    /// 3 quotient/schoolbook. 4 and 5 test variants of 0 and 1.
    pub method: usize,
    /// 2 or 3 for uniform groups, 4 for groups of four, 5 or 6 for mixed leaves.
    pub radix: usize,
    /// Log2 of a coefficient tile.
    pub tile: usize,
    /// Independently reduce all four products instead of delaying shared reductions.
    pub eager: bool,
    /// Vectors per iteration. A value of 16 selects fixed short rows.
    pub unroll: usize,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            method: 0,
            radix: 2,
            tile: 12,
            eager: false,
            unroll: 2,
        }
    }
}

/// Reusable direct 64-bit plan.
pub struct Plan64 {
    first: Vec<Words>,
    second: Vec<Words>,
    delta: Factor,
    log: usize,
    s: Schedule,
}
/// Reusable direct 128-bit plan.
pub struct Plan128 {
    first: Vec<[V; 2]>,
    second: Vec<[V; 2]>,
    delta: Factor,
    log: usize,
    s: Schedule,
}

/// Parent and left-child factors for all even and odd depths. The
/// normalized Cantor recurrence makes shorter rows prefixes of this list.
fn factors<T: Field>(d: &[T]) -> Vec<[T; 2]> {
    let mut x = vec![[T::ZERO; 2]; 1 << d.len().saturating_sub(2)];
    for j in 1..x.len() {
        let i = j.trailing_zeros() as usize;
        let [p, q] = x[j & (j - 1)];
        x[j] = [p + d[i + 1], q + d[i + 2]];
    }
    x
}

impl Plan64 {
    /// Prepares an unshifted Cantor plan with 2^log points.
    pub fn new(log: usize) -> Self {
        Self::with(log, Schedule::default())
    }
    /// Prepares a selected 64-bit kernel, with at most 2^24 points.
    pub fn with(log: usize, s: Schedule) -> Self {
        assert!(log <= 24 && s.method < 6);
        let map = |t: F| {
            let x = t.to_bits();
            if !matches!(s.method, 2 | 3) {
                return [x, 0];
            }
            // For D = X^64 and P = D + 0x1b, D*x = P*q + r.
            let q = x ^ (x >> 60) ^ (x >> 61) ^ (x >> 63);
            if s.method == 2 {
                [q, (t * F::from_bits(0x1b).unwrap()).to_bits()]
            } else {
                [x, q]
            }
        };
        let n = 1 << log.saturating_sub(2);
        let mut first = Vec::with_capacity(n);
        let mut second = if s.method == 2 || s.method == 3 {
            Vec::with_capacity(n)
        } else {
            Vec::new()
        };
        for [t, l] in factors(&F::CANTOR_BASIS[..log]) {
            let [a, c] = map(t);
            let [b, d] = map(l);
            first.push([a, b]);
            if s.method == 2 || s.method == 3 {
                second.push([c, d]);
            }
        }
        if s.method >= 4 {
            // Transpose the two adjacent final-layer triples on setup.
            second = first.clone();
            for [[_, b], [c, _]] in second.as_chunks_mut::<2>().0 {
                core::mem::swap(b, c);
            }
        }
        let delta = map(F::CANTOR_BASIS[1]).map(dup);
        Self {
            first,
            second,
            delta,
            log,
            s,
        }
    }
}
impl Plan128 {
    /// Prepares an unshifted Cantor plan with 2^log points.
    pub fn new(log: usize) -> Self {
        Self::with(log, Schedule::default())
    }
    /// Prepares a selected 128-bit kernel, with at most 2^24 points.
    pub fn with(log: usize, s: Schedule) -> Self {
        assert!(log <= 24 && s.method < 6);
        let map = |t: G| {
            // SAFETY: polynomial bits occupy two little-endian lanes.
            let v = unsafe { vreinterpretq_u64_p128(t.to_bits()) };
            if !matches!(s.method, 2 | 3) {
                columns(v)
            } else {
                [v, xor(v, flip(v))]
            }
        };
        let n = 1 << log.saturating_sub(2);
        let mut first = Vec::with_capacity(if s.method == 4 { 2 * n } else { n });
        let mut second = if s.method == 0 {
            Vec::with_capacity(n)
        } else {
            Vec::new()
        };
        for [t, l] in factors(&G::CANTOR_BASIS[..log]) {
            let [a, c] = map(t);
            let [b, d] = map(l);
            if s.method == 4 {
                first.push([a, b]);
                first.push([c, d]);
            } else if s.method == 0 {
                first.push([a, b]);
                second.push([c, d]);
            } else {
                // SAFETY: polynomial bits occupy two little-endian lanes.
                first.push([t, l].map(|v| unsafe { vreinterpretq_u64_p128(v.to_bits()) }));
            }
        }
        let delta = map(G::CANTOR_BASIS[1]);
        Self {
            first,
            second,
            delta,
            log,
            s,
        }
    }
}
#[inline(always)]
fn step<O: Ops>(x: V, y: V, f: Factor) -> (V, V) {
    let a = xor(x, O::fold(O::mul(y, f)));
    (a, xor(y, a))
}

#[inline(always)]
fn quad<O: Ops, const E: bool>([a, b, c, d]: [V; 4], [p, q, r]: Triple) -> [V; 4] {
    if E {
        let (a, c) = step::<O>(a, c, p);
        let (b, d) = step::<O>(b, d, p);
        let (x, y) = step::<O>(a, b, q);
        let (z, w) = step::<O>(c, d, r);
        return [x, y, z, w];
    }
    O::fused([a, b, c, d], [p, q, r])
}

#[inline(always)]
fn oct<O: Ops, const E: bool>(mut x: [V; 8], t: Factor, l: Triple, r: Triple) -> [V; 8] {
    for i in 0..4 {
        (x[i], x[i + 4]) = step::<O>(x[i], x[i + 4], t);
    }
    let [a, b, c, d, e, f, g, h] = x;
    let [a, b, c, d] = quad::<O, E>([a, b, c, d], l);
    let [e, f, g, h] = quad::<O, E>([e, f, g, h], r);
    [a, b, c, d, e, f, g, h]
}

#[inline(always)]
fn skinny<O: Ops, const E: bool>(v: &mut [Words; 4], m: Triple) {
    let [a, b, c, d] = v.map(reg);
    let [a, b, c, d] = quad::<O, E>([zip(a, c), top(a, c), zip(b, d), top(b, d)], m);
    *v = [zip(a, b), zip(c, d), top(a, b), top(c, d)].map(words);
}

#[inline(never)]
fn bundled<O: Ops, const E: bool, const U: usize>([a, b, c, d]: [&mut [Words]; 4], t: Triple) {
    let [a, b, c, d] = [a, b, c, d].map(|x| x.as_chunks_mut::<U>().0);
    for (((a, b), c), d) in a.iter_mut().zip(b).zip(c).zip(d) {
        for i in 0..U {
            let vals = [a[i], b[i], c[i], d[i]].map(reg);
            [a[i], b[i], c[i], d[i]] = quad::<O, E>(vals, t).map(words);
        }
    }
}

#[inline(always)]
fn stripe<O: Ops, const E: bool>(data: [&mut [Words]; 4], j: usize, m: Triple, u: usize) {
    let h = data[0].len();
    if j == 0 {
        let [a, b, c, d] = data;
        for (((a, b), c), d) in a.iter_mut().zip(b).zip(c).zip(d) {
            let t = xor(reg(*b), reg(*d));
            let (x, y) = step::<O>(xor(reg(*a), reg(*c)), t, m[2]);
            *b = words(xor(reg(*a), reg(*b)));
            *c = words(x);
            *d = words(y);
        }
    } else if u >= 8 && h.is_multiple_of(8) {
        bundled::<O, E, 8>(data, m);
    } else if u >= 4 && h.is_multiple_of(4) {
        bundled::<O, E, 4>(data, m);
    } else if u >= 2 && h.is_multiple_of(2) {
        bundled::<O, E, 2>(data, m);
    } else {
        bundled::<O, E, 1>(data, m);
    }
}

fn one<O: Ops>(op: &O, v: &mut [Words], j: usize) {
    let t = op.tw(j / 2)[1 + j % 2];
    if O::NARROW && v.len() == 1 {
        let (a, b) = step::<O>(dup(v[0][0]), dup(v[0][1]), t);
        v[0] = words(zip(a, b));
        return;
    }
    let (a, b) = v.split_at_mut(v.len() / 2);
    if j == 0 {
        for (x, y) in a.iter().zip(b) {
            *y = words(xor(reg(*x), reg(*y)));
        }
    } else {
        for (x, y) in a.iter_mut().zip(b) {
            let (p, q) = step::<O>(reg(*x), reg(*y), t);
            *x = words(p);
            *y = words(q);
        }
    }
}

#[inline(never)]
fn two<O: Ops, const E: bool>(op: &O, v: &mut [Words], j: usize, k: usize, u: usize) {
    let len = 1 << (k - usize::from(O::NARROW));
    if len == 2 {
        if v.len() == 2 {
            let [a, b] = v[0];
            let [c, d] = v[1];
            let [a, b, c, d] = quad::<O, E>([a, b, c, d].map(dup), op.tw(j));
            v[0] = words(zip(a, b));
            v[1] = words(zip(c, d));
        } else {
            for (i, b) in v.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                skinny::<O, E>(b, op.adjacent(j + 2 * i));
            }
        }
        return;
    }
    if len == 4 {
        for (i, v) in v.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *v = quad::<O, E>(v.map(reg), op.tw(j + i)).map(words);
        }
        return;
    }
    if u >= 16 {
        match len {
            8 => return blocks::fixed::<O, E, 8>(op, v, j),
            16 => return blocks::fixed::<O, E, 16>(op, v, j),
            32 => return blocks::fixed::<O, E, 32>(op, v, j),
            64 => return blocks::fixed::<O, E, 64>(op, v, j),
            _ => {}
        }
    }
    for (i, block) in v.chunks_exact_mut(len).enumerate() {
        let (l, r) = block.split_at_mut(len / 2);
        let (a, b) = l.split_at_mut(len / 4);
        let (c, d) = r.split_at_mut(len / 4);
        stripe::<O, E>([a, b, c, d], j + i, op.tw(j + i), u);
    }
}

#[inline(never)]
fn three<O: Ops, const E: bool>(op: &O, v: &mut [Words], j: usize, k: usize) {
    let len = 1 << (k - usize::from(O::NARROW));
    if len == 4 {
        for (i, b) in v.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let p = op.tw(j + i)[0];
            let [a, c, d, e] = b.map(reg);
            let (a, d) = step::<O>(a, d, p);
            let (c, e) = step::<O>(c, e, p);
            *b = [a, c, d, e].map(words);
            skinny::<O, E>(b, op.adjacent(2 * (j + i)));
        }
        return;
    }
    if len == 8 {
        for (i, b) in v.as_chunks_mut::<8>().0.iter_mut().enumerate() {
            let j = j + i;
            *b = oct::<O, E>(b.map(reg), op.tw(j)[0], op.tw(2 * j), op.tw(2 * j + 1)).map(words);
        }
        return;
    }
    for (i, block) in v.chunks_exact_mut(len).enumerate() {
        let j = j + i;
        let (t, l, r) = (op.tw(j)[0], op.tw(2 * j), op.tw(2 * j + 1));
        let h = len / 8;
        let mut parts = block.chunks_exact_mut(h);
        let x: [_; 8] = core::array::from_fn(|_| parts.next().unwrap());
        // Each z indexes the same column across all disjoint slices.
        #[allow(clippy::needless_range_loop)]
        for z in 0..h {
            let a = core::array::from_fn(|m| reg(x[m][z]));
            let y = oct::<O, E>(a, t, l, r).map(words);
            for i in 0..8 {
                x[i][z] = y[i];
            }
        }
    }
}

fn levels<O: Ops, const E: bool>(
    op: &O,
    v: &mut [Words],
    start: usize,
    mut k: usize,
    stop: usize,
    s: Schedule,
) {
    while k > stop {
        let j = start >> k;
        match k - stop {
            1 => {
                for (i, chunk) in v
                    .chunks_exact_mut(1 << (k - usize::from(O::NARROW)))
                    .enumerate()
                {
                    one(op, chunk, j + i);
                }
                k -= 1;
            }
            2 => {
                two::<O, E>(op, v, j, k, s.unroll);
                k -= 2;
            }
            4.. if s.radix == 4 || (s.radix == 6 && k - stop == 4) => {
                blocks::four::<O, E>(op, v, j, k);
                k -= 4;
            }
            _ if s.radix == 3 || (s.radix == 5 && k - stop == 3) => {
                three::<O, E>(op, v, j, k);
                k -= 3;
            }
            _ => {
                two::<O, E>(op, v, j, k, s.unroll);
                k -= 2;
            }
        }
    }
}

fn finish<O: Ops, const E: bool>(op: &O, v: &mut [Words], start: usize, mut k: usize, s: Schedule) {
    let mut tile = s.tile.min(k).max(1);
    if s.radix != 3 && k % 2 != tile % 2 {
        one(op, v, start >> k);
        k -= 1;
    }
    tile = tile.min(k);
    if s.radix == 3 && (k - tile) % 3 == 1 {
        one(op, v, start >> k);
        k -= 1;
    }
    levels::<O, E>(op, v, start, k, tile, s);
    let stride = 1 << tile;
    for (i, b) in v
        .chunks_exact_mut(stride >> usize::from(O::NARROW))
        .enumerate()
    {
        levels::<O, E>(op, b, start + i * stride, tile, 0, s);
    }
}

macro_rules! select {
    ($obj:expr, $s:expr, $ring:ident, $func:ident, $($arg:expr),*) => {{
        macro_rules! invoke {
            ($m:literal, $e:literal) => {
                $func::<$ring<$m>, $e>(&$ring::<$m>($obj), $($arg),*)
            };
        }
        match ($s.method, $s.eager) {
            (0, false) => invoke!(0, false),
            (0, true) => invoke!(0, true),
            (1, false) => invoke!(1, false),
            (1, true) => invoke!(1, true),
            (2, false) => invoke!(2, false),
            (2, true) => invoke!(2, true),
            (3, false) => invoke!(3, false),
            (3, true) => invoke!(3, true),
            (4, false) => invoke!(4, false),
            (4, true) => invoke!(4, true),
            (5, false) => invoke!(5, false),
            (5, true) => invoke!(5, true),
            _ => unreachable!(),
        }
    }};
}

fn handle_stripe<O: Ops, const E: bool>(op: &O, v: [&mut [Words]; 4], block: usize, s: Schedule) {
    stripe::<O, E>(v, block, op.tw(block), s.unroll);
}

macro_rules! methods {
    ($plan:ident,$f:ty,$ring:ident,$word:ty) => {
        impl $plan {
            /// Table payload in bytes, excluding vector headers and capacity rounding.
            pub fn bytes(&self) -> usize {
                size_of_val(self.first.as_slice()) + size_of_val(self.second.as_slice())
            }

            fn data(values: &mut [$f]) -> &mut [Words] {
                const _: () = assert!(
                    size_of::<$f>() == size_of::<$word>()
                        && align_of::<$f>() >= align_of::<Words>()
                );
                assert!(size_of_val(values).is_multiple_of(16));
                // SAFETY: Each field is a single unrestricted integer. The
                // size check excludes padding, so it occupies offset zero.
                // Alignment is sufficient, all bit patterns are valid, and
                // the new slice spans the same unique borrow.
                unsafe {
                    core::slice::from_raw_parts_mut(
                        values.as_mut_ptr().cast(),
                        size_of_val(values) / 16,
                    )
                }
            }
            /// Evaluates a complete plan in place.
            pub fn forward(&self, values: &mut [$f]) {
                assert_eq!(values.len(), 1 << self.log);
                self.finish(values, 0);
            }
            /// Completes all stages of a nonempty aligned coefficient subarray.
            pub fn finish(&self, values: &mut [$f], start: usize) {
                assert!(values.len().is_power_of_two() && start.is_multiple_of(values.len()));
                assert!(
                    start
                        .checked_add(values.len())
                        .is_some_and(|n| n <= 1 << self.log)
                );
                if values.len() == 1 {
                    return;
                }
                let k = values.len().ilog2() as usize;
                select!(
                    self,
                    self.s,
                    $ring,
                    finish,
                    Self::data(values),
                    start,
                    k,
                    self.s
                );
            }
            /// Runs exactly two descending levels, starting at log block size `level`.
            pub fn pair(&self, values: &mut [$f], start: usize, level: usize) {
                assert!((2..=self.log).contains(&level));
                assert!(
                    start.is_multiple_of(1 << level) && values.len().is_multiple_of(1 << level)
                );
                assert!(
                    start
                        .checked_add(values.len())
                        .is_some_and(|n| n <= 1 << self.log)
                );
                select!(
                    self,
                    self.s,
                    $ring,
                    two,
                    Self::data(values),
                    start >> level,
                    level,
                    self.s.unroll
                );
            }
            /// Updates four equal quarter stripes of one radix-four block.
            /// Binary64 requires an even number of entries per stripe.
            pub fn stripe(&self, quarters: [&mut [$f]; 4], block: usize) {
                assert!(quarters.iter().all(|q| q.len() == quarters[0].len()));
                select!(
                    self,
                    self.s,
                    $ring,
                    handle_stripe,
                    quarters.map(Self::data),
                    block,
                    self.s
                );
            }
        }
    };
}

methods!(Plan64, F, Narrow, u64);
methods!(Plan128, G, Wide, u128);
