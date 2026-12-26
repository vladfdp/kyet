//! Pointer-free, by-value products composed into two-stage and eight-point kernels.

use super::*;

const DIRECT: usize = 0;
const SCALAR_TABLE: usize = 1;
const PAIR: usize = 2;
const PAIR_TABLE: usize = 3;
const PAIR_FOLD: usize = 4;
const PAIR_BYTE: usize = 5;

#[inline(always)]
fn scalar_table(x: u64, y: u64) -> u64 {
    // SAFETY: all operations use registers on an AES+NEON target.
    unsafe {
        let p = vreinterpretq_u64_p128(vmull_p64(x, y));
        let m = high(p, vdupq_n_u64(C));
        let r = lookup::<false>(vzip2q_u64(m, m));
        vgetq_lane_u64::<0>(xor3(p, m, r))
    }
}

#[inline(always)]
/// Packs adjacent polynomial words into two vector lanes.
pub(super) fn from_words(words: [u64; 2]) -> V {
    // SAFETY: both types hold two consecutive u64 lanes, all bits valid.
    unsafe { core::mem::transmute(words) }
}

#[inline(always)]
/// Returns the low and high polynomial lanes.
pub(super) fn words(v: V) -> [u64; 2] {
    // SAFETY: both types hold two consecutive u64 lanes, all bits valid.
    unsafe { core::mem::transmute(v) }
}

#[inline(always)]
fn multiply<const K: usize>(x: [u64; 2], y: [u64; 2]) -> [u64; 2] {
    if K == DIRECT {
        return core::array::from_fn(|i| (f(x[i]) * f(y[i])).to_bits());
    }
    if K == SCALAR_TABLE {
        return core::array::from_fn(|i| scalar_table(x[i], y[i]));
    }
    // SAFETY: all operations use registers on an AES+NEON target.
    unsafe {
        let (a, t) = (from_words(x), from_words(y));
        let (p0, p1) = (low(a, t), high(a, t));
        let c = vdupq_n_u64(C);
        let (m0, m1) = (high(p0, c), high(p1, c));
        if K == PAIR {
            let x = xor3(p0, m0, high(m0, c));
            let y = xor3(p1, m1, high(m1, c));
            return words(vzip1q_u64(x, y));
        }
        let carry = vzip2q_u64(m0, m1);
        let r = if K == PAIR_BYTE {
            // Each carry fits in four bits. Multiply the two bytes in parallel.
            let k = vreinterpretq_u8_u64(carry);
            let even = vuzp1q_u8(k, k);
            vreinterpretq_u64_p16(vmull_p8(
                vreinterpret_p8_u8(vget_low_u8(even)),
                vdup_n_p8(C as u8),
            ))
        } else {
            lookup::<false>(carry)
        };
        if K == PAIR_FOLD {
            let subtotal = vzip1q_u64(veorq_u64(p0, m0), veorq_u64(p1, m1));
            return words(veorq_u64(subtotal, r));
        }
        words(xor3(vzip1q_u64(p0, p1), vzip1q_u64(m0, m1), r))
    }
}

#[inline(always)]
fn step<const K: usize>(a: [u64; 2], b: [u64; 2], t: [u64; 2]) -> ([u64; 2], [u64; 2]) {
    let v = multiply::<K>(b, t);
    let lo = core::array::from_fn(|i| a[i] ^ v[i]);
    let hi = core::array::from_fn(|i| lo[i] ^ b[i]);
    (lo, hi)
}

#[inline(always)]
fn radix4<const K: usize>([a, b, c, d]: [[u64; 2]; 4], p: u64, q: u64, r: u64) -> [[u64; 2]; 4] {
    let (a, c) = step::<K>(a, c, [p; 2]);
    let (b, d) = step::<K>(b, d, [p; 2]);
    let (a, b) = step::<K>(a, b, [q; 2]);
    let (c, d) = step::<K>(c, d, [r; 2]);
    [a, b, c, d]
}

#[inline(always)]
fn groups<const K: usize, const W: usize>(data: &mut [u64], h: usize, p: u64, q: u64, r: u64) {
    let (x, y) = data.split_at_mut(2 * h);
    let (a, b) = x.split_at_mut(h);
    let (c, d) = y.split_at_mut(h);

    for (((a, b), c), d) in a
        .chunks_exact_mut(W)
        .zip(b.chunks_exact_mut(W))
        .zip(c.chunks_exact_mut(W))
        .zip(d.chunks_exact_mut(W))
    {
        for j in (0..W).step_by(2) {
            let load = |s: &[u64]| [s[j], s[j + 1]];
            let out = radix4::<K>([load(a), load(b), load(c), load(d)], p, q, r);
            for (dst, result) in [&mut *a, &mut *b, &mut *c, &mut *d].into_iter().zip(out) {
                dst[j..j + 2].copy_from_slice(&result);
            }
        }
    }
}

fn leaf<const K: usize>(data: &mut [u64], rows: &[Row]) {
    for (j, eight) in data.as_chunks_mut::<8>().0.iter_mut().enumerate() {
        let p = rows[2].t[j];
        let q = &rows[1].t[2 * j..2 * j + 2];
        let r = &rows[0].t[4 * j..4 * j + 4];
        let input = core::array::from_fn(|i| [eight[2 * i], eight[2 * i + 1]]);
        let [a, b, c, d] = radix4::<K>(input, p, q[0], q[1]);
        let (ab_l, ab_h) = step::<K>([a[0], b[0]], [a[1], b[1]], [r[0], r[1]]);
        let (cd_l, cd_h) = step::<K>([c[0], d[0]], [c[1], d[1]], [r[2], r[3]]);
        *eight = [
            ab_l[0], ab_h[0], ab_l[1], ab_h[1], cd_l[0], cd_h[0], cd_l[1], cd_h[1],
        ];
    }
}

#[inline(never)]
fn transform<const K: usize, const W: usize>(data: &mut [u64], rows: &[Row]) {
    let mut log = rows.len();
    if log < 3 {
        return scalar(data, rows);
    }
    if log.is_multiple_of(2) {
        log -= 1;
        let t = rows[log].t[0];
        let (a, b) = data.split_at_mut(1 << log);
        for (u, v) in a
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(b.as_chunks_mut::<2>().0.iter_mut())
        {
            (*u, *v) = step::<K>(*u, *v, [t; 2]);
        }
    }
    while log > 3 {
        log -= 2;
        let h = 1 << log;
        for (j, chunk) in data.chunks_exact_mut(4 * h).enumerate() {
            let p = rows[log + 1].t[j];
            let q = &rows[log].t[2 * j..2 * j + 2];
            if h >= W {
                groups::<K, W>(chunk, h, p, q[0], q[1]);
            } else {
                groups::<K, 2>(chunk, h, p, q[0], q[1]);
            }
        }
    }
    leaf::<K>(data, rows);
}

/// Registers the pointer-free kernels in the common comparison.
pub(super) fn append(ks: &mut Vec<(String, Transform)>) {
    macro_rules! family {
        ($name:literal,$k:ident) => {
            for (n, f) in [
                (2, transform::<$k, 2> as Transform),
                (4, transform::<$k, 4>),
                (8, transform::<$k, 8>),
                (16, transform::<$k, 16>),
            ] {
                ks.push((format!("fused-{}-{n}", $name), f));
            }
        };
    }
    family!("scalar", DIRECT);
    family!("scalar-table", SCALAR_TABLE);
    family!("pair", PAIR);
    family!("pair-table", PAIR_TABLE);
    family!("pair-fold", PAIR_FOLD);
    family!("pair-byte", PAIR_BYTE);
}
