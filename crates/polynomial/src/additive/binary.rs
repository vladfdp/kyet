//! Two normalized layers per pass with explicit, reusable parent and left factors.

use super::{AdditiveNtt, AdditiveNttError};
use alloc::vec::Vec;
use kyet_field::{Binary64, Binary128, BinaryField};

/// An additive transform with compact radix-four factor tables.
///
/// Obtain it from [`AdditiveNtt`] over [`Binary64`] or [`Binary128`] with
/// `prepare_radix4`. Supports arbitrary public directions and shifts, and the
/// same normalized basis and point order as the borrowed plan. On Apple
/// AArch64 with AES and NEON, two outputs can share an unreduced product.
/// Arithmetic is variable-time.
///
/// Preprocessing takes O(√n) operations and field elements. Every two levels
/// with 2^b blocks use 2^s pairs for the low bits and, if b > s, another
/// 2^(b-s) pairs for the high bits, with s = min(b, max(8, ceil(b/2))).
/// Each row has two vector headers. Calls use constant field scratch per
/// worker. Serial transforms allocate nothing.
///
/// ```
/// use kyet_field::{Binary64 as F, Field};
/// use kyet_polynomial::AdditiveNtt;
/// let domain = AdditiveNtt::<F>::cantor(4, F::ONE).unwrap();
/// let prepared = domain.prepare_radix4();
/// let mut coeffs = [F::ONE; 16];
/// prepared.forward(&mut coeffs).unwrap();
/// prepared.inverse(&mut coeffs).unwrap();
/// assert_eq!(coeffs, [F::ONE; 16]);
/// ```
pub struct PreparedBinaryNtt<'a, F> {
    plan: &'a AdditiveNtt<F>,
    rows: Vec<Factors<F>>,
}

/// A factor pair is an affine function of the block index. Store its value
/// for the low bits and the independent linear contribution of the high bits.
struct Factors<F> {
    low: Vec<[F; 2]>,
    high: Vec<[F; 2]>,
}

impl<F: BinaryField> Factors<F> {
    fn new(parent: &super::Stage<F>, child: &super::Stage<F>, bits: usize) -> Self {
        // Keep the small rows contiguous. The two tables grow as sqrt(n)
        // once a row contains at least 2^16 pairs.
        let split = bits.div_ceil(2).max(8).min(bits);
        let mut current = [parent.offset, child.offset];
        let low = (0..1usize << split)
            .map(|j| {
                if j != 0 {
                    let k = j.trailing_zeros() as usize;
                    current[0] += parent.deltas[k];
                    current[1] += child.deltas[k + 1] + child.deltas[0];
                }
                current
            })
            .collect();
        let mut high = Vec::new();
        if bits > split {
            current = [F::ZERO; 2];
            // Increment only the high bits. A stage delta includes the low
            // directions as well, so XOR off their prefix in each coordinate.
            high = (0..1usize << (bits - split))
                .map(|j| {
                    if j != 0 {
                        let k = split + j.trailing_zeros() as usize;
                        current[0] += parent.deltas[k] + parent.deltas[split - 1];
                        current[1] += child.deltas[k + 1] + child.deltas[split];
                    }
                    current
                })
                .collect();
        }
        Self { low, high }
    }

    #[cfg(feature = "parallel")]
    fn at(&self, index: usize) -> [F; 2] {
        let n = self.low.len();
        let [t, l] = self.low[index % n];
        if self.high.is_empty() {
            [t, l]
        } else {
            let [p, q] = self.high[index / n];
            [t + p, l + q]
        }
    }

    #[inline]
    fn layer(
        &self,
        data: &mut [F],
        first: usize,
        block: usize,
        delta: F,
        apply: impl Fn(&mut [F], &[[F; 2]], [F; 2], F),
    ) {
        let count = data.len() / block;
        debug_assert!(count.is_power_of_two() && first.is_multiple_of(count));
        if self.high.is_empty() {
            apply(data, &self.low[first..][..count], [F::ZERO; 2], delta);
            return;
        }
        // Every tile starts on a multiple of its own block count. Its
        // interval therefore lies inside one low table or spans whole tables.
        let n = self.low.len();
        let take = count.min(n);
        let factors = &self.low[first % n..][..take];
        for (i, slice) in data.chunks_exact_mut(block * take).enumerate() {
            apply(slice, factors, self.high[first / n + i], delta);
        }
    }
}

impl<'a, F: BinaryField> PreparedBinaryNtt<'a, F> {
    fn new(plan: &'a AdditiveNtt<F>) -> Self {
        let rows = plan
            .stages
            .chunks_exact(2)
            .enumerate()
            .map(|(i, pair)| Factors::new(&pair[1], &pair[0], plan.stages.len() - 2 * i - 2))
            .collect();
        Self { plan, rows }
    }

    /// The unpaired highest layer when the dimension is odd.
    fn top<const INV: bool>(lo: &mut [F], hi: &mut [F], t: F) {
        for (a, b) in lo.iter_mut().zip(hi) {
            if INV {
                *b += *a;
            }
            if !t.is_zero() {
                *a += b.mul_by_constant(t);
            }
            if !INV {
                *b += *a;
            }
        }
    }

    fn layers<const INV: bool>(
        &self,
        data: &mut [F],
        base: usize,
        width: usize,
        levels: usize,
        apply: impl Fn(&mut [F], &[[F; 2]], [F; 2], F) + Copy,
    ) {
        let tile = levels.min(12usize.saturating_sub(width.ilog2() as usize) / 2);
        let stride = width << (2 * tile);
        let layer = |slice: &mut [F], index: usize, i: usize| {
            let h = width << (2 * i + 2);
            let start = (base + index * stride) / h;
            self.rows[i].layer(slice, start, h, self.plan.stages[2 * i].deltas[0], apply);
        };
        if !INV {
            for i in (tile..levels).rev() {
                layer(data, 0, i);
            }
        }
        if tile > 0 {
            for (j, chunk) in data.chunks_exact_mut(stride).enumerate() {
                for step in 0..tile {
                    let i = if INV { step } else { tile - 1 - step };
                    layer(chunk, j, i);
                }
            }
        }
        if INV {
            for i in tile..levels {
                layer(data, 0, i);
            }
        }
    }

    fn run<const INV: bool>(
        &self,
        data: &mut [F],
        width: usize,
        apply: impl Fn(&mut [F], &[[F; 2]], [F; 2], F) + Copy,
    ) -> Result<(), AdditiveNttError> {
        self.plan.check(data, width)?;
        let top = |data: &mut [F]| {
            if !self.plan.stages.len().is_multiple_of(2) {
                let t = self.plan.stages.last().unwrap().offset;
                let (lo, hi) = data.split_at_mut(data.len() / 2);
                Self::top::<INV>(lo, hi, t);
            }
        };
        if !INV {
            top(data);
        }
        self.layers::<INV>(data, 0, width, self.rows.len(), apply);
        if INV {
            top(data);
        }
        Ok(())
    }
}

#[cfg(feature = "parallel")]
impl<F: BinaryField + Send + Sync> PreparedBinaryNtt<'_, F> {
    fn parallel<const INV: bool>(
        &self,
        data: &mut [F],
        apply: impl Fn(&mut [F], &[[F; 2]], [F; 2], F) + Copy + Send + Sync,
        stripe: impl Fn([&mut [F]; 4], [F; 2], F) + Sync,
    ) -> Result<(), AdditiveNttError> {
        use rayon::prelude::*;
        self.plan.check(data, 1)?;
        if data.len() < 1 << 14 || rayon::current_num_threads() == 1 {
            return self.run::<INV>(data, 1, apply);
        }
        // Allocate enough independent ranges for load balancing across
        // heterogeneous workers, keeping at least one cache tile in each.
        const GRAIN: usize = 512;
        let worker_bits = rayon::current_num_threads().next_power_of_two().ilog2() as usize;
        let stop = self
            .rows
            .len()
            .saturating_sub((worker_bits + 3).div_ceil(2))
            .max(6);
        let top = |v: &mut [F]| {
            if !self.plan.stages.len().is_multiple_of(2) {
                let t = self.plan.stages.last().unwrap().offset;
                let (lo, hi) = v.split_at_mut(v.len() / 2);
                lo.par_chunks_mut(GRAIN)
                    .zip(hi.par_chunks_mut(GRAIN))
                    .for_each(|(a, b)| Self::top::<INV>(a, b, t));
            }
        };
        let outer = |v: &mut [F], i: usize| {
            let delta = self.plan.stages[2 * i].deltas[0];
            let h = 1 << (2 * i);
            v.par_chunks_mut(4 * h).enumerate().for_each(|(j, chunk)| {
                let map = self.rows[i].at(j);
                let (lo, hi) = chunk.split_at_mut(2 * h);
                let (a, b) = lo.split_at_mut(h);
                let (c, d) = hi.split_at_mut(h);
                (
                    a.par_chunks_mut(GRAIN),
                    b.par_chunks_mut(GRAIN),
                    c.par_chunks_mut(GRAIN),
                    d.par_chunks_mut(GRAIN),
                )
                    .into_par_iter()
                    .for_each(|(a, b, c, d)| stripe([a, b, c, d], map, delta))
            });
        };
        if !INV {
            top(data);
            for i in (stop..self.rows.len()).rev() {
                outer(data, i);
            }
        }
        let stride = 1 << (2 * stop);
        data.par_chunks_mut(stride)
            .enumerate()
            .for_each(|(j, slice)| {
                self.layers::<INV>(slice, j * stride, 1, stop, apply);
            });
        if INV {
            for i in stop..self.rows.len() {
                outer(data, i);
            }
            top(data);
        }
        Ok(())
    }
}

macro_rules! prepared {
    ($f:ty) => {
        impl AdditiveNtt<$f> {
            /// Precomputes factors for repeated normalized transforms.
            ///
            /// Use a public domain. See [`PreparedBinaryNtt`] for the O(√n)
            /// preprocessing cost and retained storage.
            pub fn prepare_radix4(&self) -> PreparedBinaryNtt<'_, $f> {
                PreparedBinaryNtt::new(self)
            }
        }
        impl PreparedBinaryNtt<'_, $f> {
            /// Evaluates one normalized polynomial in place.
            ///
            /// Requires exactly the domain size. Length errors leave the input intact.
            pub fn forward(&self, data: &mut [$f]) -> Result<(), AdditiveNttError> {
                self.forward_batch(data, 1)
            }
            /// Recovers one normalized coefficient vector in place.
            ///
            /// Requires exactly the domain size. Length errors leave the input intact.
            pub fn inverse(&self, data: &mut [$f]) -> Result<(), AdditiveNttError> {
                self.inverse_batch(data, 1)
            }
            /// Evaluates one normalized polynomial with the current Rayon pool.
            ///
            /// Uses the layout and checks of [`Self::forward`]. Requires the
            /// optional `parallel` feature. Small transforms run serially.
            /// Uses no extra field buffer. Rayon manages worker stacks,
            /// scheduling and first-use pool initialization.
            #[cfg(feature = "parallel")]
            pub fn forward_parallel(&self, data: &mut [$f]) -> Result<(), AdditiveNttError> {
                self.parallel::<false>(
                    data,
                    <$f>::radix4_forward_translated,
                    <$f>::radix4_forward_columns,
                )
            }

            /// Interpolates one normalized polynomial with the current Rayon pool.
            ///
            /// Uses the layout and checks of [`Self::inverse`] and the same
            /// scheduling and scratch as [`Self::forward_parallel`].
            #[cfg(feature = "parallel")]
            pub fn inverse_parallel(&self, data: &mut [$f]) -> Result<(), AdditiveNttError> {
                self.parallel::<true>(
                    data,
                    <$f>::radix4_inverse_translated,
                    <$f>::radix4_inverse_columns,
                )
            }

            /// Evaluates interleaved columns in place.
            ///
            /// Each row stores `width` consecutive words. Checks positive
            /// width and exact total length before any writes.
            pub fn forward_batch(
                &self,
                data: &mut [$f],
                width: usize,
            ) -> Result<(), AdditiveNttError> {
                self.run::<false>(data, width, <$f>::radix4_forward_translated)
            }
            /// Interpolates interleaved columns in place.
            ///
            /// Uses the layout and checks of [`Self::forward_batch`].
            pub fn inverse_batch(
                &self,
                data: &mut [$f],
                width: usize,
            ) -> Result<(), AdditiveNttError> {
                self.run::<true>(data, width, <$f>::radix4_inverse_translated)
            }
        }
    };
}

prepared!(Binary64);
prepared!(Binary128);

#[cfg(all(test, feature = "parallel"))]
mod tests {
    use super::*;
    use kyet_field::Field;

    #[test]
    fn parallel_factor_lookup_crosses_low_table() {
        for bits in [9, 17, 18] {
            let domain = AdditiveNtt::<Binary64>::cantor(bits + 2, Binary64::ONE).unwrap();
            let prepared = domain.prepare_radix4();
            let row = &prepared.rows[0];
            let end = row.low.len();
            for index in [0, end - 1, end, end + 1, (1 << bits) - 1] {
                let x = domain.point(index << 2).unwrap();
                assert_eq!(row.at(index), [x.square() + x, x]);
            }
        }
    }
}
