//! Two-level decomposition of the indices of radix-four maps.

use super::kernel::neon;
use core::arch::aarch64::*;
use kyet_field::{Binary64, Tower64, Tower128};
use neon::{Map, Maps, xor3};
type V = uint8x16_t;

/// Storage for a group of 64 neighboring radix-four blocks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// Select the three byte maps by XOR of their low and high indices.
    Direct,
    /// Store the expanded maps for all n/4 blocks.
    Cached,
    /// XOR two sets of three maps from the low and high parts of the index.
    Shared,
}

#[derive(Clone, Copy)]
struct Group {
    byte: [u8; 3],
    // (v,z*v) for the parent and both children. The latter differ by β₁.
    mix: [[Map; 2]; 2],
}

impl Group {
    fn new(t: u16, l: u16, m: &Maps) -> Self {
        let correction = |a: u16| {
            let v = usize::from(a >> 8);
            [m.row[v], m.row[m.z[v] as usize]]
        };
        Self {
            byte: [t as u8, l as u8, l as u8],
            mix: [correction(t), correction(l)],
        }
    }
}

/// Each level selects a prefix of the same low and high tables.
pub struct Bands {
    m: usize,
    method: Mode,
    maps: Maps,
    low: [[u8; 3]; 64],
    groups: Vec<Group>,
    cache: Vec<[Map; 3]>,
}

#[inline(always)]
fn correct<const KIND: usize>(x: V, prod: V, [v, zv]: [Map; 2]) -> V {
    if KIND == 0 {
        return prod;
    }
    // SAFETY: NEON registers use consecutive little-endian pairs of bytes.
    unsafe {
        let odd = vreinterpretq_u8_u16(vdupq_n_u16(0xff00));
        let corr = if KIND == 1 { x } else { zv.product(x) };
        xor3(prod, v.product(vrev16q_u8(x)), vandq_u8(corr, odd))
    }
}

impl Bands {
    /// Prepare an unshifted Cantor domain of 512 through 65,536 points.
    pub fn new(m: usize, method: Mode) -> Self {
        assert!((9..=16).contains(&m));
        let beta = Binary64::CANTOR_BASIS[..m]
            .iter()
            .map(|x| u16::try_from(x.to_tower().to_bits()).unwrap())
            .collect::<Vec<_>>();
        let w = |mut i: usize| {
            let mut s = 0;
            while i != 0 {
                s ^= beta[i.trailing_zeros() as usize + 1];
                i &= i - 1;
            }
            s
        };
        let byte = core::array::from_fn::<_, 128, _>(|i| u8::try_from(w(i)).unwrap());
        let maps = Maps::new(&byte);
        // z * high(β₈) = 1 for the chosen Cantor chain. This removes
        // two register lookups from each correction in that group.
        assert_eq!(maps.z[(beta[8] >> 8) as usize], 1);
        let low = core::array::from_fn(|i| [byte[i], byte[2 * i], byte[2 * i + 1]]);
        let groups = (0..1 << (m - 8))
            .map(|g| Group::new(w(g << 6), w(g << 7), &maps))
            .collect::<Vec<_>>();
        let mut cache = Vec::new();
        if method == Mode::Cached {
            cache.reserve_exact(1 << (m - 2));
            for g in &groups {
                for idx in &low {
                    cache.push(core::array::from_fn(|j| {
                        maps.row[(idx[j] ^ g.byte[j]) as usize]
                    }));
                }
            }
        }
        Self {
            m,
            method,
            maps,
            low,
            groups,
            cache,
        }
    }

    /// Retained map and index payload including inline storage.
    pub fn bytes(&self) -> usize {
        size_of::<Self>()
            + size_of_val(&*self.maps.row)
            + size_of_val(&*self.maps.trio)
            + size_of_val(&*self.groups)
            + size_of_val(&*self.cache)
    }

    /// Transform one native tower polynomial in place.
    pub fn forward64(&self, x: &mut [Tower64]) {
        assert_eq!(x.len(), 1 << self.m);
        // SAFETY: the unique slice contains transparent 64-bit words with all bit patterns valid.
        self.forward(
            unsafe { std::slice::from_raw_parts_mut(x.as_mut_ptr().cast(), size_of_val(x)) },
            8,
        )
    }

    /// Transform one native tower polynomial in place.
    pub fn forward128(&self, x: &mut [Tower128]) {
        assert_eq!(x.len(), 1 << self.m);
        // SAFETY: the unique slice contains transparent 128-bit words with all bit patterns valid.
        self.forward(
            unsafe { std::slice::from_raw_parts_mut(x.as_mut_ptr().cast(), size_of_val(x)) },
            16,
        )
    }

    fn forward(&self, data: &mut [u8], width: usize) {
        let start = 8 - (self.m % 2);
        let mut rem = self.m - start;
        self.maps.tiny(data, start, width << rem);
        while rem > 0 {
            rem -= 2;
            let h = width << rem;
            match self.method {
                Mode::Direct => self.level::<0>(data, h),
                Mode::Cached => self.level::<1>(data, h),
                Mode::Shared => self.level::<2>(data, h),
            }
        }
    }

    #[inline(never)]
    fn level<const MODE: usize>(&self, data: &mut [u8], h: usize) {
        assert!(h == 8 || h.is_multiple_of(16));
        for (i, band) in data.chunks_exact_mut(256 * h).enumerate() {
            match i {
                0 => self.band::<MODE, 0, 0>(band, i, h),
                1 => self.band::<MODE, 0, 1>(band, i, h),
                2 | 3 => self.band::<MODE, 1, 2>(band, i, h),
                _ => self.band::<MODE, 2, 2>(band, i, h),
            }
        }
    }

    #[inline(always)]
    fn band<const MODE: usize, const P: usize, const C: usize>(
        &self,
        data: &mut [u8],
        i: usize,
        h: usize,
    ) {
        let g = self.groups[i];
        let upper = g.byte.map(|b| self.maps.row[b as usize]);
        let [tp, tc] = g.mix;
        for (j, chunk) in data.chunks_exact_mut(4 * h).enumerate() {
            // SAFETY: h is 8 or a positive multiple of 16. The short
            // case reads two 16-byte halves and writes the full 32 bytes.
            // Otherwise all vector accesses stay inside a single quarter.
            unsafe {
                let [t, l, r] = match MODE {
                    0 => core::array::from_fn(|k| {
                        self.maps.row[(self.low[j][k] ^ g.byte[k]) as usize]
                    }),
                    1 => self.cache[i * 64 + j],
                    _ => core::array::from_fn(|k| {
                        let (x, y) = (self.maps.trio[j][k], upper[k]);
                        Map(veorq_u8(x.0, y.0), veorq_u8(x.1, y.1))
                    }),
                };
                let ptr = chunk.as_mut_ptr();
                let parent = |x: V, y: V| veorq_u8(x, correct::<P>(y, t.product(y), tp));
                if h == 8 {
                    let y = vld1q_u8(ptr.add(16));
                    let x = parent(vld1q_u8(ptr), y);
                    let (x, y) = (
                        vreinterpretq_u64_u8(x),
                        vreinterpretq_u64_u8(veorq_u8(x, y)),
                    );
                    let a = vuzp1q_u64(x, y);
                    let b = vuzp2q_u64(x, y);
                    let mask = vreinterpretq_u8_u64(vcombine_u64(
                        vdup_n_u64(0),
                        vdup_n_u64(0x1010101010101010),
                    ));
                    let v = vreinterpretq_u8_u64(b);
                    let q = correct::<C>(v, l.two(r, v, mask), tc);
                    let x = veorq_u64(a, vreinterpretq_u64_u8(q));
                    vst2q_u64(ptr.cast(), uint64x2x2_t(x, veorq_u64(b, x)));
                } else {
                    for k in (0..h).step_by(16) {
                        let p = ptr.add(k);
                        let c = vld1q_u8(p.add(2 * h));
                        let d = vld1q_u8(p.add(3 * h));
                        let a = parent(vld1q_u8(p), c);
                        let b = parent(vld1q_u8(p.add(h)), d);
                        let x = veorq_u8(a, correct::<C>(b, l.product(b), tc));
                        let s = veorq_u8(b, d);
                        let y = xor3(a, c, correct::<C>(s, r.product(s), tc));
                        vst1q_u8(p, x);
                        vst1q_u8(p.add(h), veorq_u8(x, b));
                        vst1q_u8(p.add(2 * h), y);
                        vst1q_u8(p.add(3 * h), veorq_u8(y, s));
                    }
                }
            }
        }
    }
}
