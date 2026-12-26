//! Two-limb representatives with one canonicalization at tile exit.

use super::compact::ops::{V, high, lanes, low, xor, xor3};
use super::plan::Plan64;
use core::arch::aarch64::vgetq_lane_u64;
use kyet_field::{Binary64 as F, Field};

#[inline(always)]
fn canonical(x: V) -> F {
    let c = lanes(0, 0x1b);
    let r = high(x, c);
    // SAFETY: extracts the fully reduced low limb.
    let bits = unsafe { vgetq_lane_u64::<0>(xor3(x, r, high(r, c))) };
    F::from_bits(bits).unwrap()
}

fn column(t: F) -> V {
    let y = t * F::from_bits(0x1b).unwrap();
    lanes(t.to_bits(), y.to_bits())
}

#[inline(always)]
fn pair(a: V, b: V, t: V) -> [V; 2] {
    // Represent b = b0 + X^64 b1. Each limb product fits in 127 bits.
    let a = xor3(a, low(b, t), high(b, t));
    [a, xor(b, a)]
}

#[derive(Clone, Copy)]
struct Factors([V; 2]);

impl Factors {
    fn new(j: usize) -> Self {
        let factor = |mut i: usize| {
            let mut s = F::ZERO;
            while i != 0 {
                s += F::CANTOR_BASIS[1 + i.trailing_zeros() as usize];
                i &= i - 1;
            }
            column(s)
        };
        Self([factor(j), factor(j * 2)])
    }

    #[inline(always)]
    fn apply<const DIRECT: bool>(self, other: Self, right: V) -> impl Fn([V; 4]) -> [V; 4] {
        let [t, l] = self.0;
        let t = xor(t, other.0[0]);
        let l = xor(l, other.0[1]);
        let r = xor(l, right);
        move |[a, b, c, d]| {
            // DIRECT has zero upper input limbs and enters the redundant
            // representation while applying the first two levels.
            let enter = |x: V, y: V| {
                if DIRECT {
                    let u = xor(x, low(y, t));
                    [u, xor(u, y)]
                } else {
                    pair(x, y, t)
                }
            };
            let [a, c] = enter(a, c);
            let [b, d] = enter(b, d);
            let [a, b] = pair(a, b, l);
            let [c, d] = pair(c, d, r);
            [a, b, c, d]
        }
    }
}

/// A Binary64 plan with a reusable tile of two-limb representatives.
pub(super) struct Lazy {
    top: Plan64,
    m: usize,
    tile: usize,
    lo: Vec<Factors>,
    hi: Vec<Factors>,
    right: V,
    work: Vec<V>,
}

impl Lazy {
    /// Allocates one tile and the upper and lower factor tables.
    pub(super) fn new(m: usize, tile: usize) -> Self {
        assert!(tile <= m && m <= 20 && tile >= 2 && tile.is_multiple_of(2));
        let n = 1 << tile;
        Self {
            top: Plan64::new(m - tile, F::ZERO),
            m,
            tile,
            lo: (0..n / 4).map(Factors::new).collect(),
            hi: (0..1 << (m - tile))
                .map(|j| Factors::new(j * (n / 4)))
                .collect(),
            right: column(F::CANTOR_BASIS[1]),
            work: vec![lanes(0, 0); n],
        }
    }

    /// Returns all heap payloads and the child delta in bytes.
    pub(super) fn bytes(&self) -> usize {
        self.top.bytes()
            + (self.lo.len() + self.hi.len()) * size_of::<Factors>()
            + self.work.len() * size_of::<V>()
            + size_of::<V>()
    }

    /// Evaluates canonical Binary64 words using a separate tile expansion.
    pub(super) fn run(&mut self, data: &mut [F]) {
        self.process::<false>(data)
    }
    /// Evaluates the same transform with fused entry and paired reduction.
    pub(super) fn fused(&mut self, data: &mut [F]) {
        self.process::<true>(data)
    }

    fn process<const FUSED: bool>(&mut self, data: &mut [F]) {
        assert_eq!(data.len(), 1 << self.m);
        let width = 1 << self.tile;
        self.top.forward_batch(data, width);
        for (i, chunk) in data.chunks_exact_mut(width).enumerate() {
            let mut h = width;
            if FUSED && width > 4 {
                h /= 4;
                let top = self.lo[i % h].apply::<true>(self.hi[i / h], self.right);
                let (l, r) = chunk.split_at(2 * h);
                let (a, b) = l.split_at(h);
                let (c, d) = r.split_at(h);
                let (u, v) = self.work.split_at_mut(2 * h);
                let (p, q) = u.split_at_mut(h);
                let (r, s) = v.split_at_mut(h);
                for k in 0..h {
                    let x = [a[k], b[k], c[k], d[k]].map(|m| lanes(m.to_bits(), 0));
                    [p[k], q[k], r[k], s[k]] = top(x);
                }
            } else {
                for (dst, x) in self.work.iter_mut().zip(chunk.iter()) {
                    *dst = lanes(x.to_bits(), 0);
                }
            }
            while h > 4 {
                h /= 4;
                let start = i * (width / (4 * h));
                let base = self.hi[start / (width / 4)];
                let row = &self.lo[start % (width / 4)..];
                for (v, &factor) in self.work.chunks_exact_mut(4 * h).zip(row) {
                    let quad = factor.apply::<false>(base, self.right);
                    let (a, v) = v.split_at_mut(h);
                    let (b, v) = v.split_at_mut(h);
                    let (c, d) = v.split_at_mut(h);
                    for (((a, b), c), d) in a.iter_mut().zip(b).zip(c).zip(d) {
                        [*a, *b, *c, *d] = quad([*a, *b, *c, *d]);
                    }
                }
            }
            for ((x, y), &t) in self
                .work
                .as_chunks::<4>()
                .0
                .iter()
                .zip(chunk.as_chunks_mut::<4>().0)
                .zip(&self.lo)
            {
                let out = t.apply::<false>(self.hi[i], self.right)(*x);
                if FUSED {
                    let pack = |a, b| {
                        let v = super::compact::ops::residues([a, b]);
                        // SAFETY: NEON is enabled. Both result lanes are initialized.
                        let [x, y] = unsafe { [vgetq_lane_u64::<0>(v), vgetq_lane_u64::<1>(v)] };
                        [F::from_bits(x).unwrap(), F::from_bits(y).unwrap()]
                    };
                    let [a, b] = pack(out[0], out[1]);
                    let [c, d] = pack(out[2], out[3]);
                    *y = [a, b, c, d];
                } else {
                    *y = out.map(canonical);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redundant_words_keep_their_residue() {
        let mut seed = 0x75df5da8c317479eu64;
        let mut sample = || {
            seed = seed.wrapping_mul(0x9e3779b97f4a7c15).wrapping_add(1);
            seed
        };
        for _ in 0..1000 {
            let a = lanes(sample(), sample());
            let b = lanes(sample(), sample());
            let t = F::from_bits(sample()).unwrap();
            let [x, y] = pair(a, b, column(t));
            assert_eq!(canonical(x), canonical(a) + canonical(b) * t);
            assert_eq!(canonical(y), canonical(b) + canonical(x));
        }
    }
}
