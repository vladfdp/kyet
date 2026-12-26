//! Contiguous two-level passes and groups of four levels.

use super::*;

/// A fixed-width two-level pass avoids dynamic splitting for short quarters.
#[inline(never)]
pub(super) fn fixed<O: Ops, const E: bool, const N: usize>(op: &O, v: &mut [Words], j: usize) {
    let h = N / 4;
    for (i, b) in v.as_chunks_mut::<N>().0.iter_mut().enumerate() {
        let t = op.tw(j + i);
        for k in 0..h {
            let input = core::array::from_fn(|m| reg(b[m * h + k]));
            let y = quad::<O, E>(input, t);
            for m in 0..4 {
                b[m * h + k] = words(y[m]);
            }
        }
    }
}

/// Keep all 16 scalar entries in eight vectors for the final four levels.
#[inline(never)]
fn leaf64<O: Ops, const E: bool>(op: &O, v: &mut [Words], j: usize) {
    for (i, b) in v.as_chunks_mut::<8>().0.iter_mut().enumerate() {
        let t = op.tw(j + i);
        let mut y = *b;
        for k in 0..2 {
            let x = core::array::from_fn(|m| reg(y[2 * m + k]));
            let z = quad::<O, E>(x, t);
            for m in 0..4 {
                y[2 * m + k] = words(z[m]);
            }
        }
        let [l, r] = y.as_chunks_mut::<4>().0 else {
            unreachable!()
        };
        skinny::<O, E>(l, op.adjacent(4 * (j + i)));
        skinny::<O, E>(r, op.adjacent(4 * (j + i) + 2));
        *b = y;
    }
}

#[inline(always)]
fn full<O: Ops, const E: bool>(op: &O, mut x: [V; 16], j: usize) -> [V; 16] {
    let t = op.tw(j);
    for k in 0..4 {
        let col = core::array::from_fn(|i| x[4 * i + k]);
        let y = quad::<O, E>(col, t);
        for i in 0..4 {
            x[4 * i + k] = y[i];
        }
    }
    for (i, row) in x.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *row = quad::<O, E>(*row, op.tw(4 * j + i));
    }
    x
}

/// Radix sixteen combines five radix-four groups per column.
#[inline(never)]
pub(super) fn four<O: Ops, const E: bool>(op: &O, v: &mut [Words], j: usize, k: usize) {
    let len = 1 << (k - usize::from(O::NARROW));
    if len == 8 {
        return leaf64::<O, E>(op, v, j);
    }
    if len == 16 {
        for (i, b) in v.as_chunks_mut::<16>().0.iter_mut().enumerate() {
            *b = full::<O, E>(op, b.map(reg), j + i).map(words);
        }
        return;
    }
    for (i, chunk) in v.chunks_exact_mut(len).enumerate() {
        let h = len / 16;
        let mut chunks = chunk.chunks_exact_mut(h);
        let slices: [_; 16] = core::array::from_fn(|_| chunks.next().unwrap());
        // Each z indexes the same column across all disjoint slices.
        #[allow(clippy::needless_range_loop)]
        for z in 0..h {
            let x = core::array::from_fn(|m| reg(slices[m][z]));
            let y = full::<O, E>(op, x, j + i);
            for i in 0..16 {
                slices[i][z] = words(y[i]);
            }
        }
    }
}
