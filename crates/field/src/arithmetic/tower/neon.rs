//! Apply fixed Tower8 products through two 16-byte register lookups.

use super::{Tower8, Tower16, TowerButterflies};
use core::arch::aarch64::*;

#[derive(Clone, Copy)]
struct Map(uint8x16_t, uint8x16_t);

impl Map {
    fn new([lo, hi]: &[[u8; 16]; 2]) -> Self {
        // SAFETY: Each input array contains 16 bytes. This module requires NEON.
        unsafe { Self(vld1q_u8(lo.as_ptr()), vld1q_u8(hi.as_ptr())) }
    }

    #[inline(always)]
    fn product(self, x: uint8x16_t) -> uint8x16_t {
        // SAFETY: NEON is enabled for every build of this module.
        unsafe {
            let low = vandq_u8(x, vdupq_n_u8(15));
            let high = vshrq_n_u8::<4>(x);
            veorq_u8(vqtbl1q_u8(self.0, low), vqtbl1q_u8(self.1, high))
        }
    }
}

/// Updates complete groups of 16 byte-field butterflies.
#[inline]
pub(super) fn apply8<const INV: bool>(
    a: &mut [Tower8],
    b: &mut [Tower8],
    t: Tower8,
    table: &TowerButterflies,
) {
    let map = Map::new(&table.nibble[t.to_bits() as usize]);
    for (a, b) in a
        .as_chunks_mut::<16>()
        .0
        .iter_mut()
        .zip(b.as_chunks_mut::<16>().0)
    {
        // SAFETY: Tower8 is a transparent u8 with every bit pattern valid.
        // Each disjoint chunk contains exactly 16 elements.
        unsafe {
            let mut x = vld1q_u8(a.as_ptr().cast());
            let mut y = vld1q_u8(b.as_ptr().cast());
            if INV {
                y = veorq_u8(x, y);
            }
            x = veorq_u8(x, map.product(y));
            if !INV {
                y = veorq_u8(x, y);
            }
            vst1q_u8(a.as_mut_ptr().cast(), x);
            vst1q_u8(b.as_mut_ptr().cast(), y);
        }
    }
}

/// Applies the symmetric Tower8 matrix corresponding to a Tower16 factor.
#[inline]
pub(super) fn apply16<const INV: bool>(
    a: &mut [Tower16],
    b: &mut [Tower16],
    t: Tower16,
    table: &TowerButterflies,
) {
    let (u, v) = (t.to_bits() as usize & 255, t.to_bits() as usize >> 8);
    // For Z² = 1 + zZ, multiplication by u+vZ is the symmetric matrix
    // [[u,v],[v,u+zv]]. In Tower8, z has bit pattern 16. The high-nibble
    // entry for 1 therefore gives z*v directly.
    let r = Map::new(&table.nibble[u]);
    let s = Map::new(&table.nibble[v]);
    let w = Map::new(&table.nibble[u ^ table.nibble[v][1][1] as usize]);
    for (a, b) in a
        .as_chunks_mut::<16>()
        .0
        .iter_mut()
        .zip(b.as_chunks_mut::<16>().0)
    {
        // SAFETY: Tower16 is a transparent u16 with every bit pattern valid.
        // LD2/ST2 access 32 bytes per disjoint chunk. Little-endian layout
        // puts the constant coordinate first, as required by the matrix.
        unsafe {
            let mut x = vld2q_u8(a.as_ptr().cast());
            let mut y = vld2q_u8(b.as_ptr().cast());
            if INV {
                y.0 = veorq_u8(x.0, y.0);
                y.1 = veorq_u8(x.1, y.1);
            }
            x.0 = veorq_u8(x.0, r.product(y.0));
            x.1 = veorq_u8(x.1, w.product(y.1));
            if v != 0 {
                x.0 = veorq_u8(x.0, s.product(y.1));
                x.1 = veorq_u8(x.1, s.product(y.0));
            }
            if !INV {
                y.0 = veorq_u8(x.0, y.0);
                y.1 = veorq_u8(x.1, y.1);
            }
            vst2q_u8(a.as_mut_ptr().cast(), x);
            vst2q_u8(b.as_mut_ptr().cast(), y);
        }
    }
}
