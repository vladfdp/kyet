//! Shared schedule for scalar, mixed-field and interleaved transforms.

use super::{AdditiveNtt, Stage};
use kyet_field::{BinaryField, Field};

// Keep the last stages on a contiguous tile, including when a block spans
// multiple polynomials. Rounding the width down to a power of two
// targets 4096 elements and keeps a whole row even when it is wider.
const TILE_LOG: usize = 12;

impl<F: BinaryField> Stage<F> {
    /// Returns the twiddle for a random starting block, e.g. a parallel task.
    fn at(&self, block: usize) -> F {
        // Direction i is deltas[i]+deltas[i-1]. Adjacent set bits cancel
        // their shared delta, leaving the Gray code of the block index.
        let mut bits = block ^ (block >> 1);
        let mut t = self.offset;
        while bits != 0 {
            t += self.deltas[bits.trailing_zeros() as usize];
            bits &= bits - 1;
        }
        t
    }
}

#[inline(always)]
fn pair<const INV: bool, E: Field, F: Copy>(a: &mut E, b: &mut E, t: F, mul: impl Fn(E, F) -> E) {
    if INV {
        *b += *a;
    }
    *a += mul(*b, t);
    if !INV {
        *b += *a;
    }
}

fn one_stage<const INV: bool, E: Field, F: Field>(
    a: &mut [E],
    b: &mut [E],
    t: F,
    mul: impl Fn(E, F) -> E + Copy,
) {
    if t.is_zero() {
        for (x, y) in a.iter().zip(b) {
            *y += *x;
        }
    } else {
        for (x, y) in a.iter_mut().zip(b) {
            pair::<INV, _, _>(x, y, t, mul);
        }
    }
}

/// One column across four consecutive quarters, with both layers in registers.
#[inline(always)]
fn column<const INV: bool, E: Field, F: Copy>(
    [a, b, c, d]: [&mut E; 4],
    [t, l, r]: [F; 3],
    mul: impl Fn(E, F) -> E + Copy,
) {
    let (mut w, mut x, mut y, mut z) = (*a, *b, *c, *d);
    if INV {
        pair::<INV, _, _>(&mut w, &mut x, l, mul);
        pair::<INV, _, _>(&mut y, &mut z, r, mul);
    }
    pair::<INV, _, _>(&mut w, &mut y, t, mul);
    pair::<INV, _, _>(&mut x, &mut z, t, mul);
    if !INV {
        pair::<INV, _, _>(&mut w, &mut x, l, mul);
        pair::<INV, _, _>(&mut y, &mut z, r, mul);
    }
    (*a, *b, *c, *d) = (w, x, y, z);
}

fn two_stages<const INV: bool, E: Field, F: BinaryField>(
    [a, b, c, d]: [&mut [E]; 4],
    t: [F; 3],
    mul: impl Fn(E, F) -> E + Copy,
    packed: impl Fn([E; 2], F) -> [E; 2] + Copy,
) {
    // On the zero coset three of the four products vanish. Branch once
    // per block on public domain data, outside the arithmetic loop.
    if t[0].is_zero() && t[1].is_zero() {
        for (((a, b), c), d) in a.iter_mut().zip(b).zip(c).zip(d) {
            let (mut y, mut z) = (*c, *d);
            if INV {
                pair::<INV, _, _>(&mut y, &mut z, t[2], mul);
                *b += *a;
            }
            y += *a;
            z += *b;
            if !INV {
                *b += *a;
                pair::<INV, _, _>(&mut y, &mut z, t[2], mul);
            }
            (*c, *d) = (y, z);
        }
    } else if !INV
        && F::HAS_SPECIALIZED_MUL_PAIR
        && size_of::<E>() == size_of::<F>()
        && a.len().is_multiple_of(4)
    {
        paired([a, b, c, d], t, packed);
    } else {
        for (((a, b), c), d) in a.iter_mut().zip(b).zip(c).zip(d) {
            column::<INV, _, _>([a, b, c, d], t, mul);
        }
    }
}

fn quarters<E>(v: &mut [E]) -> [&mut [E]; 4] {
    let q = v.len() / 4;
    let (a, rest) = v.split_at_mut(q);
    let (b, rest) = rest.split_at_mut(q);
    let (c, d) = rest.split_at_mut(q);
    [a, b, c, d]
}

/// The final three stages of a scalar transform (the first three on inverse).
fn leaves<const INV: bool, E: Field, F: BinaryField>(
    values: &mut [E],
    start: usize,
    stages: &[Stage<F>],
    mul: impl Fn(E, F) -> E + Copy,
) {
    let (s0, s1, s2) = (&stages[0], &stages[1], &stages[2]);
    let (x, y, z) = (s0.deltas[0], s0.deltas[1], s1.deltas[0]);
    let mut t = s2.at(start >> 3);
    let mut l = s1.at(start >> 2);
    let mut p = s0.at(start >> 1);
    for (j, output) in values.as_chunks_mut::<8>().0.iter_mut().enumerate() {
        let mut block = *output;
        let [a, b, c, d, e, f, g, h] = &mut block;
        if j != 0 {
            // Advance one, two and four blocks respectively. The low bits
            // skipped in the last two stages stay zero.
            let i = ((start >> 3) + j).trailing_zeros() as usize;
            t += s2.deltas[i];
            l += s1.deltas[i + 1] + z;
            p += s0.deltas[i + 2] + y;
        }
        if INV {
            pair::<INV, _, _>(a, b, p, mul);
            pair::<INV, _, _>(c, d, p + x, mul);
            pair::<INV, _, _>(e, f, p + x + y, mul);
            pair::<INV, _, _>(g, h, p + y, mul);
        }
        let factors = [t, l, l + z];
        column::<INV, _, _>([a, c, e, g], factors, mul);
        column::<INV, _, _>([b, d, f, h], factors, mul);
        if !INV {
            pair::<INV, _, _>(a, b, p, mul);
            pair::<INV, _, _>(c, d, p + x, mul);
            pair::<INV, _, _>(e, f, p + x + y, mul);
            pair::<INV, _, _>(g, h, p + y, mul);
        }
        *output = block;
    }
}

impl<F: BinaryField> AdditiveNtt<F> {
    /// Runs stages in a half-open range, preserving the global row numbering.
    fn layers<const INV: bool, E: Field>(
        &self,
        data: &mut [E],
        start: usize,
        width: usize,
        range: core::ops::Range<usize>,
        mul: impl Fn(E, F) -> E + Copy,
        packed: impl Fn([E; 2], F) -> [E; 2] + Copy,
    ) {
        let mut hi = range.end;
        let mut lo = range.start;
        if (hi - lo) % 2 == 1 {
            let i = if INV {
                lo += 1;
                lo - 1
            } else {
                hi -= 1;
                hi
            };
            let half = width << i;
            let s = &self.stages[i];
            let base = start >> (i + 1);
            let mut t = s.at(base);
            for (j, v) in data.chunks_exact_mut(2 * half).enumerate() {
                if j != 0 {
                    t += s.deltas[(base + j).trailing_zeros() as usize];
                }
                let (a, b) = v.split_at_mut(half);
                one_stage::<INV, _, _>(a, b, t, mul);
            }
        }
        while lo < hi {
            let i = if INV {
                lo += 2;
                lo - 2
            } else {
                hi -= 2;
                hi
            };
            let parent = &self.stages[i + 1];
            let child = &self.stages[i];
            let base = start >> (i + 2);
            let mut t = parent.at(base);
            let mut l = child.at(2 * base);
            let diff = child.deltas[0];
            for (j, v) in data.chunks_exact_mut(width << (i + 2)).enumerate() {
                if j != 0 {
                    let k = (base + j).trailing_zeros() as usize;
                    t += parent.deltas[k];
                    l += child.deltas[k + 1] + diff;
                }
                two_stages::<INV, _, _>(quarters(v), [t, l, l + diff], mul, packed);
            }
        }
    }

    pub(super) fn native<const INV: bool>(
        &self,
        data: &mut [F],
        start: usize,
        width: usize,
        depth: usize,
    ) {
        self.run::<INV, _>(data, start, width, depth, F::mul_by_constant, F::mul_pair);
    }

    pub(super) fn run<const INV: bool, E: Field>(
        &self,
        data: &mut [E],
        start: usize,
        width: usize,
        depth: usize,
        mul: impl Fn(E, F) -> E + Copy,
        packed: impl Fn([E; 2], F) -> [E; 2] + Copy,
    ) {
        let tile = depth.min(TILE_LOG.saturating_sub(width.ilog2() as usize));
        let leaf = if width == 1 && tile >= 3 { 3 } else { 0 };
        if !INV {
            self.layers::<INV, _>(data, start, width, tile..depth, mul, packed);
        }
        // For many small cosets we can advance all twiddle counters together.
        let stride = if tile == depth {
            data.len()
        } else {
            width << tile
        };
        for (j, v) in data.chunks_exact_mut(stride).enumerate() {
            let row = start + (j << tile);
            if INV && leaf != 0 {
                leaves::<INV, _, _>(v, row, &self.stages, mul);
            }
            self.layers::<INV, _>(v, row, width, leaf..tile, mul, packed);
            if !INV && leaf != 0 {
                leaves::<INV, _, _>(v, row, &self.stages, mul);
            }
        }
        if INV {
            self.layers::<INV, _>(data, start, width, tile..depth, mul, packed);
        }
    }
}

#[cfg(feature = "parallel")]
impl<F: BinaryField + Send + Sync> AdditiveNtt<F> {
    /// Evaluates one novel-basis polynomial using the current Rayon pool.
    ///
    /// Identical layout, result and length checks to [`Self::forward`]. No
    /// additional field buffers are allocated. Worker stacks, scheduling and
    /// any first-use pool initialization are managed by Rayon. Small transforms
    /// run serially. Requires the optional `parallel` feature and `std`.
    pub fn forward_parallel(&self, values: &mut [F]) -> Result<(), super::AdditiveNttError> {
        self.parallel::<false>(values)
    }

    /// Interpolates in place using the current Rayon pool.
    ///
    /// Follows [`Self::inverse`] with the same scheduling and storage costs as
    /// [`Self::forward_parallel`]. Requires the optional `parallel` feature.
    pub fn inverse_parallel(&self, values: &mut [F]) -> Result<(), super::AdditiveNttError> {
        self.parallel::<true>(values)
    }

    fn parallel<const INV: bool>(&self, values: &mut [F]) -> Result<(), super::AdditiveNttError> {
        use rayon::prelude::*;
        self.check(values, 1)?;
        let m = self.stages.len();
        if m < 14 || rayon::current_num_threads() == 1 {
            self.native::<INV>(values, 0, 1, m);
            return Ok(());
        }
        // Split the broadest levels across disjoint column ranges. Once
        // there are enough independent subtransforms, give each to a task.
        let tasks = rayon::current_num_threads().next_power_of_two().ilog2() as usize;
        let outer = (tasks + 1).min(m - TILE_LOG).next_multiple_of(2);
        let stop = m - outer;
        if !INV {
            self.outer::<INV>(values, stop);
        }
        values
            .par_chunks_mut(1 << stop)
            .enumerate()
            .for_each(|(i, part)| self.native::<INV>(part, i << stop, 1, stop));
        if INV {
            self.outer::<INV>(values, stop);
        }
        Ok(())
    }

    fn outer<const INV: bool>(&self, values: &mut [F], stop: usize) {
        use rayon::prelude::*;
        let m = self.stages.len();
        for step in (0..m - stop).step_by(2) {
            let i = if INV { stop + step } else { m - step - 2 };
            let parent = &self.stages[i + 1];
            let child = &self.stages[i];
            values
                .par_chunks_mut(4 << i)
                .enumerate()
                .for_each(|(j, block)| {
                    let t = [parent.at(j), child.at(2 * j), child.at(2 * j + 1)];
                    let [a, b, c, d] = quarters(block);
                    const GRAIN: usize = 1024;
                    a.par_chunks_mut(GRAIN)
                        .zip(b.par_chunks_mut(GRAIN))
                        .zip(c.par_chunks_mut(GRAIN))
                        .zip(d.par_chunks_mut(GRAIN))
                        .for_each(|(((a, b), c), d)| {
                            two_stages::<INV, _, _>(
                                [a, b, c, d],
                                t,
                                BinaryField::mul_by_constant,
                                F::mul_pair,
                            )
                        });
                });
        }
    }
}

/// Two forward layers across four columns at a time, in independent lane pairs.
fn paired<E: Field, F: Copy>(
    [a, b, c, d]: [&mut [E]; 4],
    [t, l, r]: [F; 3],
    packed: impl Fn([E; 2], F) -> [E; 2] + Copy,
) {
    let step = |a: &mut [E; 2], b: &mut [E; 2], t: F| {
        let [x, y] = packed(*b, t);
        a[0] += x;
        a[1] += y;
        b[0] += a[0];
        b[1] += a[1];
    };
    for (((a, b), c), d) in a
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(b.as_chunks_mut::<4>().0)
        .zip(c.as_chunks_mut::<4>().0)
        .zip(d.as_chunks_mut::<4>().0)
    {
        for j in [0, 2] {
            let load = |s: &[E; 4]| [s[j], s[j + 1]];
            let (mut w, mut x, mut y, mut z) = (load(a), load(b), load(c), load(d));
            step(&mut w, &mut y, t);
            step(&mut x, &mut z, t);
            step(&mut w, &mut x, l);
            step(&mut y, &mut z, r);
            for (dst, result) in [&mut *a, &mut *b, &mut *c, &mut *d]
                .into_iter()
                .zip([w, x, y, z])
            {
                dst[j..j + 2].copy_from_slice(&result);
            }
        }
    }
}
