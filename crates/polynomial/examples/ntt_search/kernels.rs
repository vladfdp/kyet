//! Candidate schedules share the same arithmetic, coset and point order.

use super::{F, Row, Schedule};

#[inline(always)]
fn butterfly(a: &mut F, b: &mut F, t: F) {
    *a += *b * t;
    *b += *a;
}

/// Conventional radix-two control with a fully expanded row per stage.
pub(super) fn staged(data: &mut [F], rows: &[Row]) {
    for (i, row) in rows.iter().enumerate().rev() {
        let half = 1 << i;
        for (block, &t) in data.chunks_exact_mut(half * 2).zip(&row.low) {
            let (left, right) = block.split_at_mut(half);
            for (a, b) in left.iter_mut().zip(right) {
                butterfly(a, b, t);
            }
        }
    }
}

fn radix2<const U: usize>(data: &mut [F], t: F) {
    let (a, b) = data.split_at_mut(data.len() / 2);
    // U and each half length are powers of two. There is only a remainder
    // when the entire half is shorter than one unrolled group.
    let (a, a_tail) = a.as_chunks_mut::<U>();
    let (b, b_tail) = b.as_chunks_mut::<U>();
    for (a, b) in a.iter_mut().zip(b) {
        for j in 0..U {
            butterfly(&mut a[j], &mut b[j], t);
        }
    }
    for (a, b) in a_tail.iter_mut().zip(b_tail) {
        butterfly(a, b, t);
    }
}

// Fuse two stages on a column across four consecutive quarters.
#[inline(always)]
fn column(a: &mut F, b: &mut F, c: &mut F, d: &mut F, t: [F; 3]) {
    butterfly(a, c, t[0]);
    butterfly(b, d, t[0]);
    butterfly(a, b, t[1]);
    butterfly(c, d, t[2]);
}

fn radix4<const U: usize>(data: &mut [F], t: [F; 3]) {
    let q = data.len() / 4;
    let (a, tail) = data.split_at_mut(q);
    let (b, tail) = tail.split_at_mut(q);
    let (c, d) = tail.split_at_mut(q);
    let (a, aa) = a.as_chunks_mut::<U>();
    let (b, bb) = b.as_chunks_mut::<U>();
    let (c, cc) = c.as_chunks_mut::<U>();
    let (d, dd) = d.as_chunks_mut::<U>();
    for (((a, b), c), d) in a.iter_mut().zip(b).zip(c).zip(d) {
        for j in 0..U {
            column(&mut a[j], &mut b[j], &mut c[j], &mut d[j], t);
        }
    }
    for (((a, b), c), d) in aa.iter_mut().zip(bb).zip(cc).zip(dd) {
        column(a, b, c, d, t);
    }
}

// Specialize a fixed-size leaf so LLVM sees each remaining butterfly stride.
#[inline(always)]
fn leaf<const N: usize>(block: &mut [F; N], twiddle: impl Fn(usize, usize) -> F) {
    for level in (0..N.ilog2() as usize).rev() {
        let width = 2 << level;
        for j in 0..N / width {
            let t = twiddle(level, j);
            for k in 0..width / 2 {
                let a = j * width + k;
                let b = a + width / 2;
                block[a] += block[b] * t;
                block[b] += block[a];
            }
        }
    }
}

fn finish<const K: usize, const N: usize>(data: &mut [F], start: usize, rows: &[Row]) {
    for (i, output) in data.as_chunks_mut::<N>().0.iter_mut().enumerate() {
        let mut block = *output;
        let pos = start + i * N;
        leaf(&mut block, |level, j| {
            rows[level].get::<K>((pos >> (level + 1)) + j)
        });
        *output = block;
    }
}

fn packed<const N: usize, const T: usize>(data: &mut [F], start: usize, rows: &[Row]) {
    let tw = &rows[0].low.as_chunks::<T>().0[start / N..];
    for (output, tw) in data.as_chunks_mut::<N>().0.iter_mut().zip(tw) {
        let mut block = *output;
        leaf(&mut block, |level, j| tw[(N >> (level + 1)) - 1 + j]);
        *output = block;
    }
}

fn radix8(data: &mut [F], tw: [F; 7]) {
    let stride = data.len() / 8;
    for k in 0..stride {
        let mut lane: [F; 8] = core::array::from_fn(|j| data[j * stride + k]);
        leaf(&mut lane, |level, j| tw[(4 >> level) - 1 + j]);
        for (j, value) in lane.into_iter().enumerate() {
            data[j * stride + k] = value;
        }
    }
}

fn stages<const K: usize, const U: usize>(
    data: &mut [F],
    start: usize,
    rows: &[Row],
    stop: usize,
    radix: usize,
) {
    let mut width = data.len();
    while width > stop {
        let i = width.ilog2() as usize - 1;
        let group = radix.min(width / stop);
        let base = start / width;
        for (j, block) in data.chunks_exact_mut(width).enumerate() {
            let b = base + j;
            let t = rows[i].get::<K>(b);
            if group == 8 {
                let u = &rows[i - 1];
                let v = &rows[i - 2];
                radix8(
                    block,
                    [
                        t,
                        u.get::<K>(b * 2),
                        u.get::<K>(b * 2 + 1),
                        v.get::<K>(b * 4),
                        v.get::<K>(b * 4 + 1),
                        v.get::<K>(b * 4 + 2),
                        v.get::<K>(b * 4 + 3),
                    ],
                );
            } else if group == 4 {
                let left = rows[i - 1].get::<K>(b * 2);
                let right = rows[i - 1].get::<K>(b * 2 + 1);
                radix4::<U>(block, [t, left, right]);
            } else {
                radix2::<U>(block, t);
            }
        }
        width /= group;
    }
}

fn execute<const K: usize, const U: usize>(
    data: &mut [F],
    start: usize,
    rows: &[Row],
    c: Schedule,
) {
    let block = if c.block == 0 {
        data.len()
    } else {
        c.block.min(data.len())
    };
    if c.depth_first && data.len() > block {
        let width = data.len() / c.radix.min(data.len() / block);
        stages::<K, U>(data, start, rows, width, c.radix);
        for (j, chunk) in data.chunks_exact_mut(width).enumerate() {
            execute::<K, U>(chunk, start + j * width, rows, c);
        }
        return;
    }
    stages::<K, U>(data, start, rows, block, c.radix);
    for (j, tile) in data.chunks_exact_mut(block).enumerate() {
        let pos = start + j * block;
        stages::<K, U>(tile, pos, rows, c.leaf, c.radix);
        match c.leaf {
            4 if c.packed => packed::<4, 3>(tile, pos, rows),
            8 if c.packed => packed::<8, 7>(tile, pos, rows),
            16 if c.packed => packed::<16, 15>(tile, pos, rows),
            1 => (),
            2 => finish::<K, 2>(tile, pos, rows),
            4 => finish::<K, 4>(tile, pos, rows),
            8 => finish::<K, 8>(tile, pos, rows),
            16 => finish::<K, 16>(tile, pos, rows),
            _ => unreachable!(),
        }
    }
}

fn dispatch<const K: usize>(data: &mut [F], rows: &[Row], c: Schedule) {
    match c.unroll {
        1 => execute::<K, 1>(data, 0, rows, c),
        2 => execute::<K, 2>(data, 0, rows, c),
        4 => execute::<K, 4>(data, 0, rows, c),
        8 => execute::<K, 8>(data, 0, rows, c),
        16 => execute::<K, 16>(data, 0, rows, c),
        32 => execute::<K, 32>(data, 0, rows, c),
        _ => unreachable!(),
    }
}

/// Apply a schedule without allocating or changing the twiddle table.
pub(super) fn run(data: &mut [F], rows: &[Row], c: Schedule) {
    match c.split {
        0 => dispatch::<0>(data, rows, c),
        4 => dispatch::<4>(data, rows, c),
        8 => dispatch::<8>(data, rows, c),
        _ => unreachable!(),
    }
}
