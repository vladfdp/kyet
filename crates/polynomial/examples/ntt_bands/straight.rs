//! Straight-line schedules for four through 32 full-width tower words.
//! Each branch is fixed by the public domain size. For the 64-bit path,
//! the two final multipliers are stored in table-lookup order.

use core::arch::aarch64::*;
use kyet_field::{Binary64, Binary128, Field, Tower8, Tower64, Tower128};

type V = uint8x16_t;
#[derive(Clone, Copy)]
struct Pair {
    low: [V; 2],
    high: [V; 2],
}

struct Table {
    pair: Box<[Pair; 8]>,
    log: usize,
}

impl Table {
    fn new(log: usize) -> Self {
        assert!((2..=5).contains(&log));
        let beta = Binary64::CANTOR_BASIS[1..5]
            .iter()
            .map(|x| Tower8::from_bits(u8::try_from(x.to_tower().to_bits()).unwrap()).unwrap())
            .collect::<Vec<_>>();
        let row = |i: usize, shift: u32| {
            let mut t = Tower8::ZERO;
            for (j, &v) in beta.iter().enumerate() {
                if i & (1 << j) != 0 {
                    t += v;
                }
            }
            let tab = core::array::from_fn::<_, 16, _>(|k| {
                (t * Tower8::from_bits((k as u8) << shift).unwrap()).to_bits()
            });
            // SAFETY: all 16 bytes are initialized.
            unsafe { vld1q_u8(tab.as_ptr()) }
        };
        let pair = Box::new(core::array::from_fn(|i| Pair {
            low: [row(2 * i, 0), row(2 * i + 1, 0)],
            high: [row(2 * i, 4), row(2 * i + 1, 4)],
        }));
        Self { pair, log }
    }

    #[inline(always)]
    fn step(&self, i: usize, a: V, b: V) -> (V, V) {
        // SAFETY: register-only operations with statically enabled NEON.
        unsafe {
            let sum = veorq_u8(a, b);
            if i == 0 {
                return (a, sum);
            }
            let p = &self.pair[i >> 1];
            let u = vqtbl1q_u8(p.low[i & 1], vandq_u8(b, vdupq_n_u8(15)));
            let v = vqtbl1q_u8(p.high[i & 1], vshrq_n_u8::<4>(b));
            // Schedule both results independently of one another.
            #[cfg(target_feature = "sha3")]
            {
                (veor3q_u8(a, u, v), veor3q_u8(sum, u, v))
            }
            #[cfg(not(target_feature = "sha3"))]
            {
                let t = veorq_u8(u, v);
                (veorq_u8(a, t), veorq_u8(sum, t))
            }
        }
    }

    #[inline(always)]
    fn end(&self, i: usize, a: V, b: V) -> uint64x2x2_t {
        // SAFETY: two 64-bit lanes in each input. Bit 4 selects the multiplier.
        unsafe {
            let tab = &self.pair[i];
            let (a, b) = (vreinterpretq_u64_u8(a), vreinterpretq_u64_u8(b));
            let x = vuzp1q_u64(a, b);
            let y = vuzp2q_u64(a, b);
            let v = vreinterpretq_u8_u64(y);
            let mask =
                vreinterpretq_u8_u64(vcombine_u64(vdup_n_u64(0), vdup_n_u64(0x1010101010101010)));
            let l = vorrq_u8(vandq_u8(v, vdupq_n_u8(15)), mask);
            let h = vorrq_u8(vshrq_n_u8::<4>(v), mask);
            let p = vqtbl2q_u8(uint8x16x2_t(tab.low[0], tab.low[1]), l);
            let q = vqtbl2q_u8(uint8x16x2_t(tab.high[0], tab.high[1]), h);
            let t = vreinterpretq_u64_u8(veorq_u8(p, q));
            uint64x2x2_t(veorq_u64(x, t), veorq_u64(veorq_u64(x, y), t))
        }
    }

    #[inline(always)]
    fn tile<const N: usize, const PAIRS: bool>(&self, data: &mut [u8], start: usize) {
        assert!(matches!(N, 2 | 4 | 8 | 16));
        assert_eq!(data.len(), 16 * N);
        // SAFETY: the length check covers each of N unaligned vector
        // loads and stores, including the final adjacent ST2 pairs.
        unsafe {
            let ptr = data.as_mut_ptr();
            let mut v = core::array::from_fn::<_, N, _>(|i| vld1q_u8(ptr.add(i * 16)));
            macro_rules! stage{
                ($h:literal;$($i:literal),+) => {
                    $(if $i+$h<N{
                        (v[$i],v[$i+$h])=self.step((start+$i)/(2*$h),v[$i],v[$i+$h]);
                    })+
                };
            }
            stage!(8;0,1,2,3,4,5,6,7);
            stage!(4;0,1,2,3,8,9,10,11);
            stage!(2;0,1,4,5,8,9,12,13);
            stage!(1;0,2,4,6,8,10,12,14);
            if PAIRS {
                for i in 0..N / 2 {
                    let out = self.end(start / 2 + i, v[2 * i], v[2 * i + 1]);
                    vst2q_u64(ptr.add(i * 32).cast(), out);
                }
            } else {
                for (i, &word) in v.iter().enumerate() {
                    vst1q_u8(ptr.add(i * 16), word);
                }
            }
        }
    }

    #[inline(always)]
    fn execute<const M: usize, const PAIRS: bool>(&self, data: &mut [u8]) {
        match (M, PAIRS) {
            (2, true) => self.tile::<2, true>(data, 0),
            (2, false) | (3, true) => self.tile::<4, PAIRS>(data, 0),
            (3, false) | (4, true) => self.tile::<8, PAIRS>(data, 0),
            (4, false) | (5, true) => self.tile::<16, PAIRS>(data, 0),
            (5, false) => {
                let (a, b) = data.split_at_mut(256);
                for (x, y) in a.iter().zip(b.iter_mut()) {
                    *y ^= *x;
                }
                self.tile::<16, false>(a, 0);
                self.tile::<16, false>(b, 16);
            }
            _ => unreachable!(),
        }
    }
}

macro_rules! planner {
    ($name:ident,$f:ty,$t:ty,$pairs:literal) => {
        /// A fixed table of all 16 factors needed by the small Cantor transforms.
        pub struct $name(Table);
        impl $name {
            /// Prepare 4, 8, 16 or 32 words with zero shift.
            pub fn new(log: usize, shift: $f) -> Self {
                assert!(shift.is_zero());
                Self(Table::new(log))
            }
            /// Apply a statically selected schedule. Check both lengths before mutation.
            #[inline(always)]
            pub fn fixed<const M: usize>(&self, x: &mut [$t]) {
                assert_eq!(self.0.log, M);
                assert_eq!(x.len(), 1 << M);
                // SAFETY: a unique slice of transparent tower words accepts any bits.
                let bytes = unsafe {
                    std::slice::from_raw_parts_mut(x.as_mut_ptr().cast(), size_of_val(x))
                };
                self.0.execute::<M, $pairs>(bytes)
            }
            /// Select the schedule from the prepared public size.
            #[inline]
            pub fn forward_tower(&self, x: &mut [$t]) {
                match self.0.log {
                    2 => self.fixed::<2>(x),
                    3 => self.fixed::<3>(x),
                    4 => self.fixed::<4>(x),
                    5 => self.fixed::<5>(x),
                    _ => unreachable!(),
                }
            }
        }
    };
}

planner!(Plan64, Binary64, Tower64, true);
planner!(Plan128, Binary128, Tower128, false);
