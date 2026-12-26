//! Try keeping the final three to five levels in registers at once.
//! Full-size tiles have a separate, zero-aware first invocation.

use core::arch::aarch64::*;
use kyet_field::{Binary64, Binary128, Field, Tower8, Tower64, Tower128};

type V = uint8x16_t;
#[derive(Clone, Copy)]
struct Product(V, V);

impl Product {
    fn new(t: Tower8) -> Self {
        let tab = |shift: u32| {
            let a = core::array::from_fn::<_, 16, _>(|i| {
                (t * Tower8::from_bits((i as u8) << shift).unwrap()).to_bits()
            });
            // SAFETY: NEON reads all 16 initialized bytes.
            unsafe { vld1q_u8(a.as_ptr()) }
        };
        Self(tab(0), tab(4))
    }

    #[inline(always)]
    fn step(self, a: V, b: V) -> (V, V) {
        // SAFETY: only initialized registers and compile-time NEON operations.
        unsafe {
            let lo = vqtbl1q_u8(self.0, vandq_u8(b, vdupq_n_u8(15)));
            let hi = vqtbl1q_u8(self.1, vshrq_n_u8::<4>(b));
            #[cfg(target_feature = "sha3")]
            let x = veor3q_u8(a, lo, hi);
            #[cfg(not(target_feature = "sha3"))]
            let x = veorq_u8(a, veorq_u8(lo, hi));
            (x, veorq_u8(b, x))
        }
    }

    #[inline(always)]
    fn pair(self, other: Self, x: V, y: V) -> uint64x2x2_t {
        // SAFETY: each register holds two 64-bit coefficients. Bit four
        // selects the right multiplier in the high half.
        unsafe {
            let (x, y) = (vreinterpretq_u64_u8(x), vreinterpretq_u64_u8(y));
            let a = vuzp1q_u64(x, y);
            let b = vreinterpretq_u8_u64(vuzp2q_u64(x, y));
            let mask =
                vreinterpretq_u8_u64(vcombine_u64(vdup_n_u64(0), vdup_n_u64(0x1010101010101010)));
            let lo = vqtbl2q_u8(
                uint8x16x2_t(self.0, other.0),
                vorrq_u8(vandq_u8(b, vdupq_n_u8(15)), mask),
            );
            let hi = vqtbl2q_u8(
                uint8x16x2_t(self.1, other.1),
                vorrq_u8(vshrq_n_u8::<4>(b), mask),
            );
            let out = veorq_u64(a, vreinterpretq_u64_u8(veorq_u8(lo, hi)));
            uint64x2x2_t(out, veorq_u64(out, vreinterpretq_u64_u8(b)))
        }
    }
}

struct Tiles {
    table: Box<[Product]>,
    log: usize,
}
impl Tiles {
    fn new(log: usize) -> Self {
        assert!((2..=8).contains(&log));
        let beta = Binary64::CANTOR_BASIS[1..log]
            .iter()
            .map(|x| Tower8::from_bits(u8::try_from(x.to_tower().to_bits()).unwrap()).unwrap())
            .collect::<Vec<_>>();
        let mut t = Tower8::ZERO;
        let table = (0usize..1 << (log - 1))
            .map(|j| {
                if j != 0 {
                    for &v in &beta[..=j.trailing_zeros() as usize] {
                        t += v;
                    }
                }
                Product::new(t)
            })
            .collect();
        Self { table, log }
    }

    #[inline(always)]
    fn stage<const FIRST: bool>(&self, data: &mut [V], h: usize, start: usize) {
        for (off, pair) in data.chunks_exact_mut(2 * h).enumerate() {
            let (a, b) = pair.split_at_mut(h);
            if FIRST && off == 0 {
                for (x, y) in a.iter().zip(b) {
                    // SAFETY: a vector XOR is available with NEON.
                    *y = unsafe { veorq_u8(*x, *y) };
                }
            } else {
                let map = self.table[start + off];
                for (x, y) in a.iter_mut().zip(b) {
                    (*x, *y) = map.step(*x, *y);
                }
            }
        }
    }

    #[inline(always)]
    fn leaf<const N: usize, const PAIRS: bool, const FIRST: bool>(
        &self,
        bytes: &mut [u8],
        start: usize,
    ) {
        assert!(matches!(N, 2 | 4 | 8 | 16));
        assert_eq!(bytes.len(), 16 * N);
        // SAFETY: N full vectors are read by unaligned loads. Each store
        // writes either one vector or two consecutive vectors at even i.
        unsafe {
            let addr = bytes.as_mut_ptr();
            let mut r = core::array::from_fn::<_, N, _>(|j| vld1q_u8(addr.add(16 * j)));
            if N >= 16 {
                self.stage::<FIRST>(&mut r, 8, start / 16);
            }
            if N >= 8 {
                self.stage::<FIRST>(&mut r, 4, start / 8);
            }
            if N >= 4 {
                self.stage::<FIRST>(&mut r, 2, start / 4);
            }
            self.stage::<FIRST>(&mut r, 1, start / 2);
            if PAIRS {
                for i in (0..N).step_by(2) {
                    let out = self.table[start + i].pair(self.table[start + i + 1], r[i], r[i + 1]);
                    vst2q_u64(addr.add(16 * i).cast(), out);
                }
            } else {
                for (i, &v) in r.iter().enumerate() {
                    vst1q_u8(addr.add(16 * i), v);
                }
            }
        }
    }

    #[inline(always)]
    fn run<const N: usize, const PAIRS: bool>(&self, data: &mut [u8]) {
        let mut h = data.len() / 32;
        // Run the outer splits until exactly N vectors fit in each tile.
        while h >= N {
            for (j, pair) in data.chunks_exact_mut(32 * h).enumerate() {
                let (x, y) = pair.split_at_mut(16 * h);
                if j == 0 {
                    for (a, b) in x.iter().zip(y) {
                        *b ^= *a;
                    }
                } else {
                    let p = self.table[j];
                    for (a, b) in x
                        .as_chunks_mut::<16>()
                        .0
                        .iter_mut()
                        .zip(y.as_chunks_mut::<16>().0)
                    {
                        // SAFETY: disjoint 16-byte chunks contain initialized bytes.
                        unsafe {
                            let (u, v) = p.step(vld1q_u8(a.as_ptr()), vld1q_u8(b.as_ptr()));
                            vst1q_u8(a.as_mut_ptr(), u);
                            vst1q_u8(b.as_mut_ptr(), v);
                        }
                    }
                }
            }
            h /= 2;
        }
        let (first, rest) = data.split_at_mut(16 * N);
        self.leaf::<N, PAIRS, true>(first, 0);
        for (i, chunk) in rest.chunks_exact_mut(16 * N).enumerate() {
            self.leaf::<N, PAIRS, false>(chunk, (i + 1) * N);
        }
    }
}

macro_rules! planner {
    ($name:ident,$f:ty,$t:ty,$paired:literal) => {
        /// Precomputed nibble products for one Cantor prefix.
        pub struct $name(Tiles);
        impl $name {
            /// Prepare log sizes 2 through 8 at zero shift.
            pub fn new(log: usize, shift: $f) -> Self {
                assert!(shift.is_zero());
                Self(Tiles::new(log))
            }
            /// Return the retained byte payload of the prepared multipliers.
            pub fn bytes(&self) -> usize {
                size_of_val(&*self.0.table)
            }
            /// Evaluate one tower polynomial with a fixed tile size.
            #[inline]
            pub fn fixed<const N: usize>(&self, x: &mut [$t]) {
                assert!(matches!(N, 4 | 8 | 16));
                assert_eq!(x.len(), 1 << self.0.log);
                assert!(size_of_val(x) >= 16 * N);
                // SAFETY: transparent unsigned tower words permit all bit patterns.
                self.0.run::<N, $paired>(unsafe {
                    std::slice::from_raw_parts_mut(x.as_mut_ptr().cast(), size_of_val(x))
                });
            }
            /// Evaluate one polynomial, choosing a tile that fits.
            #[inline]
            pub fn forward_tower(&self, x: &mut [$t]) {
                assert_eq!(x.len(), self.0.table.len() * 2);
                // SAFETY: transparent unsigned tower words permit all bit patterns.
                let data = unsafe {
                    std::slice::from_raw_parts_mut(x.as_mut_ptr().cast(), size_of_val(x))
                };
                match data.len() {
                    32 => self.0.leaf::<2, $paired, true>(data, 0),
                    64 => self.0.leaf::<4, $paired, true>(data, 0),
                    128 => self.0.leaf::<8, $paired, true>(data, 0),
                    256 => self.0.leaf::<16, $paired, true>(data, 0),
                    _ => self.0.run::<16, $paired>(data),
                }
            }
        }
    };
}

planner!(Plan64, Binary64, Tower64, true);
planner!(Plan128, Binary128, Tower128, false);
