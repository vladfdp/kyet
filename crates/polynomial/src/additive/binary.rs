//! Two normalized layers per pass with explicit, reusable parent and left factors.

use super::{AdditiveNtt, AdditiveNttError};
use alloc::vec::Vec;
use kyet_field::{Binary64, Binary128, BinaryField};

/// An additive transform with two precomputed factors per radix-four block.
///
/// Obtain it from [`AdditiveNtt`] over [`Binary64`] or [`Binary128`] with
/// `prepare_radix4`. Supports arbitrary public directions and shifts, and the
/// same normalized basis and point order as the borrowed plan. On Apple
/// AArch64 with AES and NEON, two outputs can share an unreduced product.
/// Arithmetic is variable-time.
///
/// For n points, preprocessing uses O(n) operations and allocates
/// `2 * floor(n / 3)` field elements plus one vector header per pair of
/// levels. Both transform directions use constant scratch and allocate
/// nothing. Use the ordinary plan when setup or retained memory dominates.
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
    rows: Vec<Vec<[F; 2]>>,
}

impl<'a, F: BinaryField> PreparedBinaryNtt<'a, F> {
    fn new(plan: &'a AdditiveNtt<F>) -> Self {
        let rows = plan
            .stages
            .chunks_exact(2)
            .enumerate()
            .map(|(i, pair)| {
                let (child, parent) = (&pair[0], &pair[1]);
                let (mut t, mut l) = (parent.offset, child.offset);
                (0..plan.size() >> (2 * i + 2))
                    .map(|j| {
                        if j != 0 {
                            let bit = j.trailing_zeros() as usize;
                            t += parent.deltas[bit];
                            // Even child indices advance by two, omitting bit 0.
                            l += child.deltas[bit + 1] + child.deltas[0];
                        }
                        [t, l]
                    })
                    .collect()
            })
            .collect();
        Self { plan, rows }
    }

    #[inline]
    fn run<const INV: bool>(
        &self,
        data: &mut [F],
        width: usize,
        apply: impl Fn(&mut [F], &[[F; 2]], F),
    ) -> Result<(), AdditiveNttError> {
        self.plan.check(data, width)?;
        let top = |data: &mut [F]| {
            if !self.plan.stages.len().is_multiple_of(2) {
                let t = self.plan.stages.last().unwrap().offset;
                let (lo, hi) = data.split_at_mut(data.len() / 2);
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
        };
        // Keep the last even number of levels inside roughly 4096 words.
        let tile = self
            .rows
            .len()
            .min(12usize.saturating_sub(width.ilog2() as usize) / 2);
        let stride = width << (2 * tile);
        let layer = |slice: &mut [F], index: usize, i: usize| {
            let h = width << (2 * i + 2);
            let start = index * stride / h;
            let factors = &self.rows[i][start..][..slice.len() / h];
            apply(slice, factors, self.plan.stages[2 * i].deltas[0]);
        };
        if !INV {
            top(data);
            for i in (tile..self.rows.len()).rev() {
                layer(data, 0, i);
            }
            if tile > 0 {
                for (j, chunk) in data.chunks_exact_mut(stride).enumerate() {
                    for i in (0..tile).rev() {
                        layer(chunk, j, i);
                    }
                }
            }
        } else {
            if tile > 0 {
                for (j, chunk) in data.chunks_exact_mut(stride).enumerate() {
                    for i in 0..tile {
                        layer(chunk, j, i);
                    }
                }
            }
            for i in tile..self.rows.len() {
                layer(data, 0, i);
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
            /// Use a public domain. See [`PreparedBinaryNtt`] for the O(n)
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
            /// Evaluates interleaved columns in place.
            ///
            /// Each row stores `width` consecutive words. Checks positive
            /// width and exact total length before any writes.
            pub fn forward_batch(
                &self,
                data: &mut [$f],
                width: usize,
            ) -> Result<(), AdditiveNttError> {
                self.run::<false>(data, width, <$f>::radix4_forward)
            }
            /// Interpolates interleaved columns in place.
            ///
            /// Uses the layout and checks of [`Self::forward_batch`].
            pub fn inverse_batch(
                &self,
                data: &mut [$f],
                width: usize,
            ) -> Result<(), AdditiveNttError> {
                self.run::<true>(data, width, <$f>::radix4_inverse)
            }
        }
    };
}

prepared!(Binary64);
prepared!(Binary128);
