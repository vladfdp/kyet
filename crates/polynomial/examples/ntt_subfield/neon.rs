//! Little-endian NEON byte maps on dense tower coordinates.

use super::Tower8;
use core::arch::aarch64::*;

type V = uint8x16_t;
#[derive(Clone, Copy)]
pub(crate) struct Map(pub(crate) V, pub(crate) V);

/// Each entry is one fixed Tower8 product on low and high nibbles.
pub(crate) struct Maps {
    pub(crate) row: Box<[Map; 256]>,
    pub(crate) z: [u8; 256],
    pub(crate) trio: Box<[[Map; 3]]>,
}

#[inline(always)]
pub(crate) fn xor3(a: V, b: V, c: V) -> V {
    // SAFETY: NEON is enabled for the module. EOR3 also requires SHA3.
    unsafe {
        #[cfg(target_feature = "sha3")]
        {
            veor3q_u8(a, b, c)
        }
        #[cfg(not(target_feature = "sha3"))]
        {
            veorq_u8(veorq_u8(a, b), c)
        }
    }
}

impl Map {
    #[inline(always)]
    pub(crate) fn product(self, x: V) -> V {
        // SAFETY: NEON is enabled and TBL selects only register lanes.
        unsafe {
            let lo = vandq_u8(x, vdupq_n_u8(15));
            let hi = vshrq_n_u8::<4>(x);
            veorq_u8(vqtbl1q_u8(self.0, lo), vqtbl1q_u8(self.1, hi))
        }
    }

    /// Applies two distinct byte maps selected by bit four of each mask byte.
    #[inline(always)]
    pub(crate) fn two(self, other: Self, x: V, mask: V) -> V {
        // SAFETY: the four tables are initialized registers.
        unsafe {
            let l = vorrq_u8(vandq_u8(x, vdupq_n_u8(15)), mask);
            let h = vorrq_u8(vshrq_n_u8::<4>(x), mask);
            veorq_u8(
                vqtbl2q_u8(uint8x16x2_t(self.0, other.0), l),
                vqtbl2q_u8(uint8x16x2_t(self.1, other.1), h),
            )
        }
    }

    /// Selects one map for each byte position in each four-byte coordinate.
    #[inline(always)]
    fn four(maps: [Self; 4], x: V) -> V {
        // SAFETY: each table consists of four initialized registers.
        unsafe {
            let [a, b, c, d] = maps;
            let mask = vreinterpretq_u8_u32(vdupq_n_u32(0x30201000));
            let l = vorrq_u8(vandq_u8(x, vdupq_n_u8(15)), mask);
            let h = vorrq_u8(vshrq_n_u8::<4>(x), mask);
            veorq_u8(
                vqtbl4q_u8(uint8x16x4_t(a.0, b.0, c.0, d.0), l),
                vqtbl4q_u8(uint8x16x4_t(a.1, b.1, c.1, d.1), h),
            )
        }
    }
}

// SAFETY: Both slices must have matching lengths divisible by 8. The only
// sub-vector case used by the transform is an isolated eight-byte word.
#[inline(always)]
fn apply(a: &mut [u8], b: &mut [u8], product: impl Fn(V) -> V) {
    debug_assert_eq!(a.len(), b.len());
    debug_assert!(a.len().is_multiple_of(8));
    // SAFETY: chunks span 16 bytes each. A short tail is read and written
    // through an eight-byte intrinsic and only when at least eight bytes exist.
    unsafe {
        let (x, xt) = a.as_chunks_mut::<16>();
        let (y, yt) = b.as_chunks_mut::<16>();
        for (u, v) in x.iter_mut().zip(y) {
            let p = vld1q_u8(u.as_ptr());
            let q = vld1q_u8(v.as_ptr());
            let r = veorq_u8(p, product(q));
            vst1q_u8(u.as_mut_ptr(), r);
            vst1q_u8(v.as_mut_ptr(), veorq_u8(q, r));
        }
        if xt.len() >= 8 && yt.len() >= 8 {
            let load = |p| vcombine_u8(vld1_u8(p), vdup_n_u8(0));
            let p = load(xt.as_ptr());
            let q = load(yt.as_ptr());
            let r = veorq_u8(p, product(q));
            vst1_u8(xt.as_mut_ptr(), vget_low_u8(r));
            vst1_u8(yt.as_mut_ptr(), vget_low_u8(veorq_u8(q, r)));
        }
    }
}

#[inline(always)]
fn split(a: &mut [u8], b: &mut [u8], p: Map, q: Map, r: Map) {
    // SAFETY: LD2 and ST2 span 32 bytes inside each disjoint chunk.
    unsafe {
        for (u, v) in a
            .as_chunks_mut::<32>()
            .0
            .iter_mut()
            .zip(b.as_chunks_mut::<32>().0)
        {
            let x = vld2q_u8(u.as_ptr());
            let y = vld2q_u8(v.as_ptr());
            let c = xor3(x.0, p.product(y.0), q.product(y.1));
            let d = xor3(x.1, q.product(y.0), r.product(y.1));
            vst2q_u8(u.as_mut_ptr(), uint8x16x2_t(c, d));
            vst2q_u8(
                v.as_mut_ptr(),
                uint8x16x2_t(veorq_u8(c, y.0), veorq_u8(d, y.1)),
            );
        }
    }
}

impl Maps {
    /// Forms 256 maps by extending the 64 products of byte basis vectors.
    pub(crate) fn new(low: &[u8]) -> Self {
        let mut table = [[[0u8; 16]; 2]; 256];
        for i in 0..8 {
            let t = Tower8::from_bits(1 << i).unwrap();
            let mut basis = [[0u8; 16]; 2];
            for (j, b) in basis.iter_mut().enumerate() {
                for k in 0..4 {
                    let s = Tower8::from_bits(1 << (4 * j + k)).unwrap();
                    let p = (t * s).to_bits();
                    for l in 0..1 << k {
                        b[l + (1 << k)] = p ^ b[l];
                    }
                }
            }
            let (lo, hi) = table.split_at_mut(1 << i);
            for (x, y) in lo.iter().zip(hi) {
                for j in 0..2 {
                    for k in 0..16 {
                        y[j][k] = x[j][k] ^ basis[j][k];
                    }
                }
            }
        }
        let z = table.map(|r| r[1][1]);
        // SAFETY: both arrays contain 16 readable bytes.
        let row = Box::new(
            table.map(|r| unsafe { Map(vld1q_u8(r[0].as_ptr()), vld1q_u8(r[1].as_ptr())) }),
        );
        let trio = low
            .as_chunks::<2>()
            .0
            .iter()
            .enumerate()
            .map(|(i, x)| [low[i], x[0], x[1]].map(|v| row[v as usize]))
            .collect();
        Self { row, z, trio }
    }

    /// Updates a row whose factors lie in the byte field.
    #[inline(never)]
    pub(crate) fn byte_row(&self, data: &mut [u8], h: usize, base: u8, low: &[u8]) {
        for (chunk, &v) in data.chunks_exact_mut(2 * h).zip(low) {
            let (a, b) = chunk.split_at_mut(h);
            let t = base ^ v;
            if t == 0 {
                for (u, v) in a.iter().zip(b) {
                    *v ^= *u;
                }
            } else {
                let t = self.row[t as usize];
                apply(a, b, |x| t.product(x));
            }
        }
    }

    /// Multiplication by u+vZ is the symmetric matrix [u,v;v,u+zv].
    #[inline(never)]
    pub(crate) fn word_row(
        &self,
        data: &mut [u8],
        h: usize,
        base: u32,
        low: &[u8],
        high: &[u32],
        deinterleave: bool,
    ) {
        for (group, &w) in data.chunks_mut(h.saturating_mul(256)).zip(high) {
            let [c, v, _, _] = (base ^ w).to_le_bytes();
            let q = self.row[v as usize];
            let d = self.z[v as usize];
            for (chunk, &b0) in group.chunks_exact_mut(2 * h).zip(low) {
                let (a, b) = chunk.split_at_mut(h);
                let u = c ^ b0;
                let p = self.row[u as usize];
                let r = self.row[(u ^ d) as usize];
                if v == 0 {
                    apply(a, b, |x| p.product(x));
                } else if deinterleave && h.is_multiple_of(32) {
                    split(a, b, p, q, r);
                } else {
                    // SAFETY: all operations are register-only NEON instructions.
                    unsafe {
                        let mask = vreinterpretq_u8_u16(vdupq_n_u16(0x1000));
                        apply(a, b, |x| {
                            veorq_u8(p.two(r, x, mask), q.product(vrev16q_u8(x)))
                        });
                    }
                }
            }
        }
    }

    /// Expand the symmetric quadratic matrix a second time over byte coordinates.
    #[inline(never)]
    pub(crate) fn double_row(
        &self,
        data: &mut [u8],
        h: usize,
        base: u32,
        low: &[u8],
        high: &[u32],
    ) {
        for (group, &w) in data.chunks_mut(h.saturating_mul(256)).zip(high) {
            let [c, v, a, b] = (base ^ w).to_le_bytes();
            let k = a ^ self.z[b as usize];
            let z = self.z[v as usize];
            let l = b ^ self.z[(v ^ k) as usize];
            let [p, q, r, s, t] = [v, v ^ k, a, k, b].map(|i| self.row[i as usize]);
            for (chunk, &b0) in group.chunks_exact_mut(2 * h).zip(low) {
                let (x, y) = chunk.split_at_mut(h);
                let u = c ^ b0;
                let diag = [u, u ^ z, u ^ b, u ^ l].map(|i| self.row[i as usize]);
                // SAFETY: these permutations act on initialized NEON registers.
                unsafe {
                    let odd = vreinterpretq_u8_u16(vdupq_n_u16(0x1000));
                    let top = vreinterpretq_u8_u32(vdupq_n_u32(0x10100000));
                    apply(x, y, |x| {
                        let rev2 = vreinterpretq_u8_u16(vrev32q_u16(vreinterpretq_u16_u8(x)));
                        let a = veorq_u8(Map::four(diag, x), p.two(q, vrev16q_u8(x), top));
                        xor3(a, r.two(s, rev2, odd), t.product(vrev32q_u8(x)))
                    });
                }
            }
        }
    }
}

#[inline(always)]
fn halves(v: &mut [u8]) -> [&mut [u8]; 4] {
    let n = v.len() / 4;
    let (a, b) = v.split_at_mut(2 * n);
    let (a, c) = a.split_at_mut(n);
    let (b, d) = b.split_at_mut(n);
    [a, c, b, d]
}

#[inline(always)]
fn step8(a: V, b: V, t: Map) -> (V, V) {
    // SAFETY: NEON arithmetic on initialized registers.
    unsafe {
        let lo = veorq_u8(a, t.product(b));
        (lo, veorq_u8(b, lo))
    }
}

#[inline(always)]
fn step16(a: uint8x16x2_t, b: uint8x16x2_t, t: [Map; 3]) -> (uint8x16x2_t, uint8x16x2_t) {
    // SAFETY: NEON arithmetic on initialized registers.
    unsafe {
        let [p, q, r] = t;
        let x = xor3(a.0, p.product(b.0), q.product(b.1));
        let y = xor3(a.1, q.product(b.0), r.product(b.1));
        (
            uint8x16x2_t(x, y),
            uint8x16x2_t(veorq_u8(x, b.0), veorq_u8(y, b.1)),
        )
    }
}

impl Maps {
    /// Fuses two byte stages across each column of four consecutive quarters.
    #[inline(never)]
    pub(crate) fn byte_pair(
        &self,
        data: &mut [u8],
        h: usize,
        top: u8,
        bottom: u8,
        low: &[u8],
        start: usize,
    ) {
        for (i, chunk) in data.chunks_exact_mut(4 * h).enumerate() {
            let j = start + i;
            let p = self.row[(top ^ low[j]) as usize];
            let q = self.row[(bottom ^ low[2 * j]) as usize];
            let r = self.row[(bottom ^ low[2 * j + 1]) as usize];
            let [a, b, c, d] = halves(chunk).map(|v| v.as_chunks_mut::<16>().0);
            for (((a, b), c), d) in a.iter_mut().zip(b).zip(c).zip(d) {
                // SAFETY: each LD1/ST1 is within a 16-byte disjoint chunk.
                unsafe {
                    let load = |v: &[u8; 16]| vld1q_u8(v.as_ptr());
                    let (l0, h0) = step8(load(a), load(c), p);
                    let (l1, h1) = step8(load(b), load(d), p);
                    let (x, y) = step8(l0, l1, q);
                    let (z, w) = step8(h0, h1, r);
                    vst1q_u8(a.as_mut_ptr(), x);
                    vst1q_u8(b.as_mut_ptr(), y);
                    vst1q_u8(c.as_mut_ptr(), z);
                    vst1q_u8(d.as_mut_ptr(), w);
                }
            }
        }
    }

    /// Fuses adjacent degree-sixteen stages. The input and output use LD2 and ST2.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn word_pair(
        &self,
        data: &mut [u8],
        h: usize,
        top: u32,
        bottom: u32,
        low: &[u8],
        high: &[u32],
        start: usize,
    ) {
        let table = |shift: u32, j: usize| {
            let [c, v, _, _] = (shift ^ high[j >> 7]).to_le_bytes();
            let u = c ^ low[j & 127];
            [u, v, u ^ self.z[v as usize]].map(|x| self.row[x as usize])
        };
        for (i, chunk) in data.chunks_exact_mut(4 * h).enumerate() {
            let j = start + i;
            let p = table(top, j);
            let q = table(bottom, 2 * j);
            let r = table(bottom, 2 * j + 1);
            let [a, b, c, d] = halves(chunk).map(|v| v.as_chunks_mut::<32>().0);
            for (((a, b), c), d) in a.iter_mut().zip(b).zip(c).zip(d) {
                // SAFETY: LD2/ST2 span exactly 32 bytes of a disjoint chunk.
                unsafe {
                    let load = |v: &[u8; 32]| vld2q_u8(v.as_ptr());
                    let (l0, h0) = step16(load(a), load(c), p);
                    let (l1, h1) = step16(load(b), load(d), p);
                    let (x, y) = step16(l0, l1, q);
                    let (z, w) = step16(h0, h1, r);
                    vst2q_u8(a.as_mut_ptr(), x);
                    vst2q_u8(b.as_mut_ptr(), y);
                    vst2q_u8(c.as_mut_ptr(), z);
                    vst2q_u8(d.as_mut_ptr(), w);
                }
            }
        }
    }

    /// Split the changing byte multiple from the degree-32 block correction.
    #[inline(never)]
    pub(crate) fn static_row(
        &self,
        data: &mut [u8],
        h: usize,
        base: u32,
        low: &[u8],
        high: &[u32],
    ) {
        for (group, &w) in data.chunks_mut(h.saturating_mul(256)).zip(high) {
            let [c, v, a, b] = (base ^ w).to_le_bytes();
            let k = a ^ self.z[b as usize];
            let z = self.z[v as usize];
            let l = b ^ self.z[(v ^ k) as usize];
            let [p, q, r, s, t] = [v, v ^ k, a, k, b].map(|i| self.row[i as usize]);
            let diag = [0, z, b, l].map(|i| self.row[i as usize]);
            for (chunk, &b0) in group.chunks_exact_mut(2 * h).zip(low) {
                let (x, y) = chunk.split_at_mut(h);
                let u = self.row[(c ^ b0) as usize];
                // SAFETY: all register operations use NEON with complete inputs.
                unsafe {
                    let odd = vreinterpretq_u8_u16(vdupq_n_u16(0x1000));
                    let top = vreinterpretq_u8_u32(vdupq_n_u32(0x10100000));
                    apply(x, y, |x| {
                        let rev2 = vreinterpretq_u8_u16(vrev32q_u16(vreinterpretq_u16_u8(x)));
                        let a = xor3(
                            u.product(x),
                            Map::four(diag, x),
                            p.two(q, vrev16q_u8(x), top),
                        );
                        xor3(a, r.two(s, rev2, odd), t.product(vrev32q_u8(x)))
                    });
                }
            }
        }
    }
}

/// All factors in a row share a subfield bound and the same affine offset.
pub(crate) struct ShortRow<'a> {
    pub(crate) data: &'a mut [u8],
    pub(crate) degree: usize,
    pub(crate) base: u32,
    pub(crate) low: &'a [u8],
    pub(crate) high: &'a [u32],
    pub(crate) masked: bool,
}

impl Maps {
    /// Specializes the final rows by their exact byte width.
    #[inline(never)]
    pub(crate) fn short<const H: usize>(&self, row: ShortRow<'_>) {
        let ShortRow {
            data,
            degree,
            base,
            low,
            high,
            masked,
        } = row;
        for (group, &w) in data.chunks_mut(256 * H).zip(high) {
            let [c, v, a, b] = (base ^ w).to_le_bytes();
            if degree == 8 || (v | a | b) == 0 {
                for (pair, &u) in group.chunks_exact_mut(2 * H).zip(low) {
                    let (x, y) = pair.split_at_mut(H);
                    let p = self.row[(c ^ u) as usize];
                    apply(x, y, |x| p.product(x));
                }
            } else if degree == 16 || (a | b) == 0 {
                let z = self.z[v as usize];
                let r = self.row[z as usize];
                let q = self.row[v as usize];
                for (pair, &u) in group.chunks_exact_mut(2 * H).zip(low) {
                    let (x, y) = pair.split_at_mut(H);
                    let p = self.row[(c ^ u) as usize];
                    let w = self.row[(c ^ u ^ z) as usize];
                    // SAFETY: all operations are register-only NEON instructions.
                    unsafe {
                        let odd = vreinterpretq_u8_u16(vdupq_n_u16(0xff00));
                        let select = vreinterpretq_u8_u16(vdupq_n_u16(0x1000));
                        if H >= 32 {
                            split(x, y, p, q, w);
                        } else if masked {
                            apply(x, y, |x| {
                                xor3(
                                    p.product(x),
                                    q.product(vrev16q_u8(x)),
                                    vandq_u8(r.product(x), odd),
                                )
                            });
                        } else {
                            apply(x, y, |x| {
                                veorq_u8(p.two(w, x, select), q.product(vrev16q_u8(x)))
                            });
                        }
                    }
                }
            } else {
                let k = a ^ self.z[b as usize];
                let z = self.z[v as usize];
                let l = b ^ self.z[(v ^ k) as usize];
                let [p, q, r, s, t] = [v, v ^ k, a, k, b].map(|i| self.row[i as usize]);
                for (pair, &u) in group.chunks_exact_mut(2 * H).zip(low) {
                    let (x, y) = pair.split_at_mut(H);
                    let u = u ^ c;
                    let diag = [u, u ^ z, u ^ b, u ^ l].map(|i| self.row[i as usize]);
                    // SAFETY: all operations are register-only NEON instructions.
                    unsafe {
                        let odd = vreinterpretq_u8_u16(vdupq_n_u16(0x1000));
                        let top = vreinterpretq_u8_u32(vdupq_n_u32(0x10100000));
                        apply(x, y, |x| {
                            let rev2 = vreinterpretq_u8_u16(vrev32q_u16(vreinterpretq_u16_u8(x)));
                            let a = veorq_u8(Map::four(diag, x), p.two(q, vrev16q_u8(x), top));
                            xor3(a, r.two(s, rev2, odd), t.product(vrev32q_u8(x)))
                        });
                    }
                }
            }
        }
    }

    /// Two final 64-bit butterflies with distinct low-byte factors.
    #[inline(never)]
    pub(crate) fn paired(&self, row: ShortRow<'_>) {
        let ShortRow {
            data,
            base,
            low,
            high,
            ..
        } = row;
        debug_assert!(data.len().is_multiple_of(32));
        // SAFETY: registers and constants use NEON. Each LD2/ST2 accesses
        // four 64-bit words inside a single 32-byte disjoint chunk.
        unsafe {
            let mask =
                vreinterpretq_u8_u64(vcombine_u64(vdup_n_u64(0), vdup_n_u64(0x1010101010101010)));
            let odd = vreinterpretq_u8_u16(vdupq_n_u16(0x1000));
            let top = vreinterpretq_u8_u32(vdupq_n_u32(0x10100000));
            for (group, &w) in data.chunks_mut(256 * 8).zip(high) {
                let [c, v, a, b] = (base ^ w).to_le_bytes();
                let k = a ^ self.z[b as usize];
                let z = self.z[v as usize];
                let l = b ^ self.z[(v ^ k) as usize];
                let [p, q, r, s, t] = [v, v ^ k, a, k, b].map(|i| self.row[i as usize]);
                let diag = [0, z, b, l].map(|i| self.row[i as usize]);
                let correction = self.row[z as usize];
                for (pair, &[e, o]) in group
                    .as_chunks_mut::<32>()
                    .0
                    .iter_mut()
                    .zip(low.as_chunks::<2>().0)
                {
                    let addr = pair.as_mut_ptr().cast::<u64>();
                    let x = vld2q_u64(addr);
                    let y = vreinterpretq_u8_u64(x.1);
                    let [e, o] = [e ^ c, o ^ c].map(|i| self.row[i as usize]);
                    let mut product = e.two(o, y, mask);
                    if (a | b) != 0 {
                        let rev2 = vreinterpretq_u8_u16(vrev32q_u16(vreinterpretq_u16_u8(y)));
                        product = xor3(product, Map::four(diag, y), p.two(q, vrev16q_u8(y), top));
                        product = xor3(product, r.two(s, rev2, odd), t.product(vrev32q_u8(y)));
                    } else if v != 0 {
                        let high_bytes = vreinterpretq_u8_u16(vdupq_n_u16(0xff00));
                        product = xor3(
                            product,
                            p.product(vrev16q_u8(y)),
                            vandq_u8(correction.product(y), high_bytes),
                        );
                    }
                    let out = veorq_u64(x.0, vreinterpretq_u64_u8(product));
                    vst2q_u64(addr, uint64x2x2_t(out, veorq_u64(x.1, out)));
                }
            }
        }
    }
}

impl Maps {
    /// Evaluates a zero-shift prefix using preordered parent and child maps.
    pub(crate) fn tiny(&self, data: &mut [u8], mut m: usize, width: usize) {
        debug_assert!(m <= 8 && width >= 8 && width.is_power_of_two());
        if !m.is_multiple_of(2) {
            let (x, y) = data.split_at_mut(data.len() / 2);
            for (p, q) in x.iter().zip(y) {
                *q ^= *p;
            }
            m -= 1;
        }
        while m > 0 {
            m -= 2;
            let h = width << m;
            match h {
                8 => self.tiny64(data),
                16 => self.tiny4::<16>(data, h),
                32 => self.tiny4::<32>(data, h),
                64 => self.tiny4::<64>(data, h),
                128 => self.tiny4::<128>(data, h),
                256 => self.tiny4::<256>(data, h),
                512 => self.tiny4::<512>(data, h),
                1024 => self.tiny4::<1024>(data, h),
                _ => self.tiny4::<0>(data, h),
            }
        }
    }

    /// Final two levels with one 64-bit coefficient per lane.
    #[inline(never)]
    fn tiny64(&self, data: &mut [u8]) {
        // SAFETY: LD1 and ST2 are bounded by each 32-byte chunk. All
        // shuffles act only on initialized little-endian NEON registers.
        unsafe {
            let mask =
                vreinterpretq_u8_u64(vcombine_u64(vdup_n_u64(0), vdup_n_u64(0x1010101010101010)));
            for (chunk, &[p, q, r]) in data.as_chunks_mut::<32>().0.iter_mut().zip(&self.trio) {
                let (x, y) = step8(
                    vld1q_u8(chunk.as_ptr()),
                    vld1q_u8(chunk.as_ptr().add(16)),
                    p,
                );
                let (x, y) = (vreinterpretq_u64_u8(x), vreinterpretq_u64_u8(y));
                let a = vuzp1q_u64(x, y);
                let b = vuzp2q_u64(x, y);
                let c = veorq_u64(
                    a,
                    vreinterpretq_u64_u8(q.two(r, vreinterpretq_u8_u64(b), mask)),
                );
                vst2q_u64(chunk.as_mut_ptr().cast(), uint64x2x2_t(c, veorq_u64(b, c)));
            }
        }
    }

    /// Fused radix-four pass. The first pair of factors is zero.
    #[inline(never)]
    fn tiny4<const H: usize>(&self, data: &mut [u8], h: usize) {
        let h = if H == 0 { h } else { H };
        assert!(h >= 16 && h.is_multiple_of(16));
        let (first, rest) = data.split_at_mut(4 * h);
        let t = self.trio[0][2];
        // SAFETY: each slice consists of four equal quarters of at least
        // 16 bytes, with length a multiple of 16. Loads and stores stay
        // inside their quarter. All four wide slices are disjoint.
        unsafe {
            let ptr = first.as_mut_ptr();
            for j in (0..h).step_by(16) {
                let a = vld1q_u8(ptr.add(j));
                let b = vld1q_u8(ptr.add(j + h));
                let c = vld1q_u8(ptr.add(j + 2 * h));
                let d = vld1q_u8(ptr.add(j + 3 * h));
                let (z, w) = step8(veorq_u8(a, c), veorq_u8(b, d), t);
                vst1q_u8(ptr.add(j + h), veorq_u8(a, b));
                vst1q_u8(ptr.add(j + 2 * h), z);
                vst1q_u8(ptr.add(j + 3 * h), w);
            }
            for (chunk, &[p, q, r]) in rest.chunks_exact_mut(4 * h).zip(&self.trio[1..]) {
                let ptr = chunk.as_mut_ptr();
                for j in (0..h).step_by(16) {
                    let a = vld1q_u8(ptr.add(j));
                    let b = vld1q_u8(ptr.add(j + h));
                    let c = vld1q_u8(ptr.add(j + 2 * h));
                    let d = vld1q_u8(ptr.add(j + 3 * h));
                    let (l0, h0) = step8(a, c, p);
                    let (l1, h1) = step8(b, d, p);
                    let (x, y) = step8(l0, l1, q);
                    let (z, w) = step8(h0, h1, r);
                    vst1q_u8(ptr.add(j), x);
                    vst1q_u8(ptr.add(j + h), y);
                    vst1q_u8(ptr.add(j + 2 * h), z);
                    vst1q_u8(ptr.add(j + 3 * h), w);
                }
            }
        }
    }
}
