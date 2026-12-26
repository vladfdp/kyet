//! A binary-linear map is the XOR of its four-bit input contributions.
//! Transpose 16 words into byte planes and use a register table per nibble.

use super::super::basis;
use core::arch::aarch64::*;

type V = uint8x16_t;
type Table<const N: usize> = [[[[u8; 16]; 2]; N]; N];

/// Builds the 16 possible contributions of each nibble to each output byte.
const fn table<const N: usize>(columns: &[u128]) -> Table<N> {
    let mut tab = [[[[0; 16]; 2]; N]; N];
    let mut i = 0;
    while i < 2 * N {
        let mut v = 1usize;
        while v < 16 {
            let column = columns[4 * i + v.trailing_zeros() as usize];
            let mut j = 0;
            while j < N {
                let t = &mut tab[i / 2][j][i % 2];
                t[v] = t[v & (v - 1)] ^ (column >> (8 * j)) as u8;
                j += 1;
            }
            v += 1;
        }
        i += 1;
    }
    tab
}

#[inline(always)]
fn shuffle<const N: usize>(tab: &Table<N>, a: [V; N]) -> [V; N] {
    // SAFETY: NEON is enabled. Both table loads read a complete 16-byte row.
    // TBL selects bytes inside a register. Table addresses depend only on i,j.
    unsafe {
        let mut dst = [vdupq_n_u8(0); N];
        for (x, row) in a.into_iter().zip(tab) {
            let lo = vandq_u8(x, vdupq_n_u8(15));
            let hi = vshrq_n_u8::<4>(x);
            for j in 0..N {
                let left = vqtbl1q_u8(vld1q_u8(row[j][0].as_ptr()), lo);
                let right = vqtbl1q_u8(vld1q_u8(row[j][1].as_ptr()), hi);
                dst[j] = veorq_u8(dst[j], veorq_u8(left, right));
            }
        }
        dst
    }
}

/// Transposes sixteen eight-byte rows into eight vector lanes of bytes.
///
/// # Safety
/// `p` must point to 128 consecutive readable bytes.
#[inline(always)]
unsafe fn decode(p: *const u8) -> [V; 8] {
    // SAFETY: each LD4 reads 64 bytes from the supplied 128-byte span.
    unsafe {
        let a = vld4q_u8(p);
        let b = vld4q_u8(p.add(64));
        [
            vuzp1q_u8(a.0, b.0),
            vuzp1q_u8(a.1, b.1),
            vuzp1q_u8(a.2, b.2),
            vuzp1q_u8(a.3, b.3),
            vuzp2q_u8(a.0, b.0),
            vuzp2q_u8(a.1, b.1),
            vuzp2q_u8(a.2, b.2),
            vuzp2q_u8(a.3, b.3),
        ]
    }
}

/// Reverses the byte-plane transpose.
///
/// # Safety
/// `p` must point to 128 consecutive writable bytes.
#[inline(always)]
unsafe fn encode(p: *mut u8, d: [V; 8]) {
    // SAFETY: each ST4 writes 64 bytes into the supplied 128-byte span.
    unsafe {
        vst4q_u8(
            p,
            uint8x16x4_t(
                vzip1q_u8(d[0], d[4]),
                vzip1q_u8(d[1], d[5]),
                vzip1q_u8(d[2], d[6]),
                vzip1q_u8(d[3], d[7]),
            ),
        );
        vst4q_u8(
            p.add(64),
            uint8x16x4_t(
                vzip2q_u8(d[0], d[4]),
                vzip2q_u8(d[1], d[5]),
                vzip2q_u8(d[2], d[6]),
                vzip2q_u8(d[3], d[7]),
            ),
        );
    }
}

#[inline(always)]
fn apply64(tab: &Table<8>, a: [u64; 16]) -> [u64; 16] {
    let mut out = [0u64; 16];
    // SAFETY: both arrays span exactly 128 bytes. NEON is enabled.
    unsafe {
        let data = decode(a.as_ptr().cast());
        encode(out.as_mut_ptr().cast(), shuffle(tab, data));
    }
    out
}

#[inline(always)]
fn apply128(tab: &Table<16>, a: [u128; 16]) -> [u128; 16] {
    let mut out = [0u128; 16];
    // SAFETY: each half contains eight u128s, exactly 128 bytes. NEON is enabled.
    unsafe {
        let l = decode(a.as_ptr().cast());
        let h = decode(a.as_ptr().add(8).cast());
        // After the first transpose, adjacent lanes are low and high
        // limbs of the same word. Unzip once more to separate the limbs.
        let x = core::array::from_fn(|i| {
            if i < 8 {
                vuzp1q_u8(l[i], h[i])
            } else {
                vuzp2q_u8(l[i - 8], h[i - 8])
            }
        });
        let d = shuffle(tab, x);
        encode(
            out.as_mut_ptr().cast(),
            core::array::from_fn(|i| vzip1q_u8(d[i], d[i + 8])),
        );
        encode(
            out.as_mut_ptr().add(8).cast(),
            core::array::from_fn(|i| vzip2q_u8(d[i], d[i + 8])),
        );
    }
    out
}

macro_rules! kernel {
    ($name:ident,$word:ty,$width:literal,$apply:ident,$matrix:ident) => {
        /// Applies the fixed basis matrix to 16 native coordinate words.
        #[inline]
        pub(super) fn $name(a: [$word; 16]) -> [$word; 16] {
            static TABLE: Table<$width> = table(&basis::$matrix);
            $apply(&TABLE, a)
        }
    };
}

kernel!(tower64, u64, 8, apply64, TOWER_TO_BINARY64);
kernel!(tower128, u128, 16, apply128, TOWER_TO_BINARY128);
kernel!(binary64, u64, 8, apply64, BINARY64_TO_TOWER);
kernel!(binary128, u128, 16, apply128, BINARY128_TO_TOWER);
