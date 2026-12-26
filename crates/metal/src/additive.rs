//! Forward additive FFT over a binary polynomial-basis subspace.
//!
//! For `N = 2^n`, evaluation point `j` is the Binary64 element with bit
//! pattern `j`. These points are distinct and span the low `n` coefficient
//! bits. Write `β_i` for the element with only bit `i` set and let `W_i(X)`
//! be the product of `X + v` over the points with indices below `2^i`.
//! Normalize each subspace polynomial as `u_i(X) = W_i(X) / W_i(β_i)`.
//!
//! Input coefficient `k` multiplies the product of `u_i` over set bits of
//! `k`, with the empty product equal to one. This basis element has degree
//! `k`. Supply exactly `N` coefficients, padding polynomials of degree less
//! than `N - 1` with zeros. Monomial coefficients require a basis change
//! before calling this transform. There is no output permutation or scaling.
//!
//! See [Lin, Chung and Han](https://arxiv.org/pdf/1404.3458v2), sections
//! II–III, equations (6), (19) and (22).

use crate::Error;
use kyet_field::{Binary64, Field};

/// Precomputed twiddle factors for one unshifted additive domain.
///
/// The plan can be reused with any coefficient vector of the same length.
pub struct AdditivePlan {
    twiddles: Vec<Binary64>,
}

impl AdditivePlan {
    /// Builds the normalized subspace factors for `2^n` points.
    ///
    /// Uses `2^n - 1` field elements and a fixed 32-element stack array.
    /// Setup takes `O(2^n + n²)` field operations, including at most `n - 1`
    /// inversions for positive `n`. Zero gives the singleton domain at zero.
    /// Rejects dimensions above 31 or an unrepresentable payload with
    /// [`Error::Limit`]. Failed reservations return [`Error::Allocation`].
    pub fn new(n: usize) -> Result<Self, Error> {
        if n >= u32::BITS as usize || (1usize << n) > isize::MAX as usize / 8 {
            return Err(Error::Limit);
        }
        let len = 1usize << n;
        let mut twiddles = Vec::new();
        twiddles
            .try_reserve_exact(len - 1)
            .map_err(|_| Error::Allocation)?;
        twiddles.resize(len - 1, Binary64::ZERO);

        // At level i the remaining columns are u_i(β_j) for j > i.
        // Initially u_0(X) = X. Each additional bit doubles the coset list.
        let mut columns = [Binary64::ZERO; u32::BITS as usize];
        for (j, value) in columns[..n].iter_mut().enumerate() {
            *value = Binary64::from_bits(1 << j).unwrap();
        }
        for i in 0..n {
            let blocks = len >> (i + 1);
            let row = &mut twiddles[blocks - 1..2 * blocks - 1];
            let higher = &mut columns[i + 1..n];
            for (bit, &image) in higher.iter().enumerate() {
                let (low, high) = row.split_at_mut(1 << bit);
                for (dst, &src) in high.iter_mut().zip(low.iter()) {
                    *dst = src + image;
                }
            }

            // u_i² + u_i vanishes on both cosets of V_i in V_(i+1).
            // β_(i+1) is outside their union, so normalization is defined.
            if let Some((pivot, rest)) = higher.split_first_mut() {
                let scale = (pivot.square() + *pivot)
                    .try_inverse()
                    .expect("independent basis");
                for v in rest {
                    *v = (v.square() + *v) * scale;
                }
            }
        }
        Ok(Self { twiddles })
    }

    /// Returns the common length of the input and output vectors.
    pub fn len(&self) -> usize {
        self.twiddles.len() + 1
    }

    /// Returns false because even the zero-dimensional domain contains zero.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// Borrows the twiddles in dispatch order, starting with the largest blocks.
    ///
    /// A stage with `b` blocks stores `b` elements starting at offset `b - 1`.
    /// Block `j` of width `2^(i+1)` uses `u_i` evaluated at the block's first point.
    pub fn twiddles(&self) -> &[Binary64] {
        &self.twiddles
    }

    /// Evaluates a polynomial in the Lin–Chung–Han basis using a CPU additive FFT.
    ///
    /// Returns the evaluations in increasing bit-pattern order. A singleton
    /// passes through unchanged. Uses one output vector and constant scratch
    /// after plan construction. Rejects a length mismatch with [`Error::Shape`]
    /// and a failed reservation with [`Error::Allocation`].
    pub fn transform(&self, coefficients: &[Binary64]) -> Result<Vec<Binary64>, Error> {
        if coefficients.len() != self.len() {
            return Err(Error::Shape);
        }
        let mut values = Vec::new();
        values
            .try_reserve_exact(self.len())
            .map_err(|_| Error::Allocation)?;
        values.extend_from_slice(coefficients);
        for i in (0..self.len().ilog2()).rev() {
            let distance = 1usize << i;
            let blocks = self.len() / (2 * distance);
            let factors = &self.twiddles[blocks - 1..2 * blocks - 1];
            for (block, &t) in values.chunks_exact_mut(2 * distance).zip(factors) {
                let (left, right) = block.split_at_mut(distance);
                // u_i is constant on each half, taking values t and t+1.
                if t.is_zero() {
                    for (a, b) in left.iter().zip(right) {
                        *b += *a;
                    }
                } else {
                    for (a, b) in left.iter_mut().zip(right) {
                        *a = *a + *b * t;
                        *b = *b + *a;
                    }
                }
            }
        }
        Ok(values)
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use native::PreparedAdditive;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod native {
    use super::*;
    use crate::{
        MetalContext,
        batch::collect_host,
        dispatch::{Buffer, Job},
    };
    use std::rc::Rc;

    /// A context-bound copy of the twiddles in one shared Metal allocation.
    ///
    /// A singleton needs no buffer. The original host plan can be dropped
    /// after preparation. Clearing the context's scratch pool preserves this copy.
    pub struct PreparedAdditive {
        owner: Rc<()>,
        len: usize,
        twiddles: Option<Buffer>,
    }

    impl MetalContext {
        /// Uploads `N - 1` twiddles for repeated forward additive FFTs.
        ///
        /// The plan and upload each hold `8(N - 1)` bytes during the copy.
        /// Returns [`Error::Limit`] if a transform buffer would exceed the
        /// device limit, or [`Error::Allocation`] if the upload cannot be allocated.
        pub fn prepare_additive(&self, plan: &AdditivePlan) -> Result<PreparedAdditive, Error> {
            if plan.len() > self.device_info().1 / 8 {
                return Err(Error::Limit);
            }
            let twiddles = if plan.len() == 1 {
                None
            } else {
                let mut buffer = self.alloc(8 * plan.twiddles.len(), false)?;
                for (dst, t) in buffer.words_mut().iter_mut().zip(plan.twiddles()) {
                    *dst = t.to_bits();
                }
                Some(buffer)
            };
            Ok(PreparedAdditive {
                owner: self.identity.clone(),
                len: plan.len(),
                twiddles,
            })
        }

        /// Evaluates Lin–Chung–Han coefficients in increasing bit-pattern order.
        ///
        /// This additive FFT uses one reusable `8N`-byte shared array, one
        /// ordered dispatch per level and one wait before copying the Rust
        /// output. A singleton is copied on the host. A foreign plan returns
        /// [`Error::Context`], a length mismatch returns [`Error::Shape`], and
        /// allocation, compilation and execution failures propagate to the caller.
        pub fn additive_fft(
            &mut self,
            plan: &PreparedAdditive,
            coefficients: &[Binary64],
        ) -> Result<Vec<Binary64>, Error> {
            if !Rc::ptr_eq(&plan.owner, &self.identity) {
                return Err(Error::Context);
            }
            if coefficients.len() != plan.len {
                return Err(Error::Shape);
            }
            let Some(twiddles) = &plan.twiddles else {
                return collect_host(coefficients.iter().copied());
            };
            let mut work = self.take(8 * plan.len, false)?;
            for (dst, value) in work.words_mut().iter_mut().zip(coefficients) {
                *dst = value.to_bits();
            }
            // The low limb is the distance exponent and the high limb is
            // the start of this stage's row in the packed twiddle buffer.
            let params: Vec<_> = (0..plan.len.ilog2())
                .rev()
                .map(|i| {
                    let blocks = plan.len >> (i + 1);
                    [u64::from(i) | ((blocks - 1) as u64) << 32]
                })
                .collect();
            let jobs: Vec<_> = params
                .iter()
                .map(|p| Job {
                    name: "additive_stage",
                    buffers: [Some(&work), Some(twiddles), None],
                    params: p,
                    threads: plan.len / 2,
                    group: 0,
                })
                .collect();
            self.submit(&jobs)?;
            let result = collect_host(
                work.words()
                    .iter()
                    .map(|&word| Binary64::from_bits(word).unwrap()),
            );
            self.recycle(work);
            result
        }
    }
}
