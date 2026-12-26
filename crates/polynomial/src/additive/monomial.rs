use super::{AdditiveNtt, AdditiveNttError};
use crate::UnivariateCoefficientPolynomial;
use alloc::{vec, vec::Vec};
use kyet_field::BinaryField;

mod prepared;
pub use prepared::PreparedMonomialConversion;

/// Sparse monic s_i, omitting the leading term, plus its normalization.
#[derive(Clone, Debug)]
pub(super) struct Divisor<F> {
    terms: Vec<(usize, F)>,
    d: F,
    inv: F,
}

impl<F: BinaryField> Divisor<F> {
    /// Records s_i and advances the linearized coefficients to s_(i+1).
    pub(super) fn next(s: &mut Vec<F>, d: F, inv: F) -> Self {
        let terms = s[..s.len() - 1]
            .iter()
            .enumerate()
            .filter(|&(_, c)| !c.is_zero())
            .map(|(i, &c)| (1 << i, c))
            .collect();
        let mut previous = F::ZERO;
        for c in s.iter_mut() {
            let square = c.square();
            *c = previous + *c * d;
            previous = square;
        }
        s.push(previous);
        Self { terms, d, inv }
    }

    /// Splits one block as r + (s_i/d) q, or reverses that split.
    fn split<const UNDO: bool>(&self, block: &mut [F]) {
        let h = block.len() / 2;
        let (lo, hi) = block.split_at_mut(h);
        if UNDO && !self.d.is_one() {
            for x in hi.iter_mut() {
                *x *= self.inv;
            }
        }
        // Every lower term has degree <= h/2. The top half of the quotient
        // is known immediately. Only it can affect the bottom half.
        if !UNDO {
            self.correct_quotient(hi);
        }
        for &(e, c) in &self.terms {
            add_scaled(&mut lo[e..], &hi[..h - e], c);
        }
        if UNDO {
            self.correct_quotient(hi);
        } else if !self.d.is_one() {
            for x in hi.iter_mut() {
                *x *= self.d;
            }
        }
    }

    fn correct_quotient(&self, hi: &mut [F]) {
        let h = hi.len();
        let (bottom, top) = hi.split_at_mut(h / 2);
        for &(e, c) in &self.terms {
            add_scaled(&mut bottom[..e], &top[h / 2 - e..], c);
        }
    }
}

fn add_scaled<F: BinaryField>(dst: &mut [F], src: &[F], c: F) {
    if c.is_one() {
        for (x, &y) in dst.iter_mut().zip(src) {
            *x += y;
        }
    } else {
        for (x, &y) in dst.iter_mut().zip(src) {
            *x += y * c;
        }
    }
}

impl<F: BinaryField> AdditiveNtt<F> {
    /// Changes ascending monomial coefficients to the normalized novel basis.
    ///
    /// Supply exactly `size()` coefficients including any trailing zeros.
    /// A length error leaves the slice intact. Recursive polynomial division
    /// by sparse subspace polynomials takes `O(n log² n)` operations in place.
    /// On Cantor directions, the [Gao–Mateer Taylor expansion] reduces this
    /// to `O(n log n log log n)` additions with no field multiplications.
    ///
    /// For repeated conversions on general directions, [`Self::prepare_monomial`]
    /// precomputes power tables to reduce the multiplication count.
    ///
    /// [Gao–Mateer Taylor expansion]: https://arxiv.org/abs/1807.07785
    pub fn monomial_to_novel(&self, values: &mut [F]) -> Result<(), AdditiveNttError> {
        self.change_basis::<false>(values)
    }

    /// Recovers ascending monomial coefficients in place, keeping trailing zeros.
    ///
    /// Inverts [`Self::monomial_to_novel`] in `O(n log² n)` operations without
    /// allocation. Requires exactly `size()` entries and checks before writing.
    pub fn novel_to_monomial(&self, values: &mut [F]) -> Result<(), AdditiveNttError> {
        self.change_basis::<true>(values)
    }

    fn change_basis<const UNDO: bool>(&self, values: &mut [F]) -> Result<(), AdditiveNttError> {
        self.check(values, 1)?;
        let m = self.stages.len();
        if self.divisors.is_empty() {
            cantor_convert::<UNDO, _>(values, m);
            return Ok(());
        }
        for step in 0..m {
            let i = if UNDO { step } else { m - 1 - step };
            let divisor = &self.divisors[i];
            for block in values.chunks_exact_mut(2 << i) {
                divisor.split::<UNDO>(block);
            }
        }
        Ok(())
    }

    /// Evaluates a monomial polynomial at all points in index order.
    ///
    /// Rejects degree at least `size()`. Allocates one `size()`-element output,
    /// including zero padding, and uses `O(n log² n)` field operations.
    pub fn evaluate(
        &self,
        polynomial: &UnivariateCoefficientPolynomial<F>,
    ) -> Result<Vec<F>, AdditiveNttError> {
        let coefficients = polynomial.coefficients();
        if coefficients.len() > self.size() {
            return Err(AdditiveNttError::DegreeTooHigh);
        }
        let mut values = vec![F::ZERO; self.size()];
        values[..coefficients.len()].copy_from_slice(coefficients);
        self.monomial_to_novel(&mut values)?;
        self.forward(&mut values)?;
        Ok(values)
    }

    /// Interpolates values in point order to a polynomial in the monomial basis.
    ///
    /// Requires exactly `size()` entries. Reuses the input allocation, removes
    /// trailing zeros and takes `O(n log² n)` field operations.
    pub fn interpolate(
        &self,
        mut values: Vec<F>,
    ) -> Result<UnivariateCoefficientPolynomial<F>, AdditiveNttError> {
        self.inverse(&mut values)?;
        self.novel_to_monomial(&mut values)?;
        Ok(UnivariateCoefficientPolynomial::from_coefficients(values))
    }
}

/// Gao–Mateer Taylor expansion at X^(2^k)+X, across all blocks in parallel lanes.
///
/// For a Cantor chain, s_i is the i-fold iterate of X²+X. Therefore s_k
/// has just two terms for k a power of two, and s_(k+j) = s_j ∘ s_k.
/// Use the largest such k below the dimension to separate the high variables
/// (in s_k) from the low variables (in X), then repeat for each half.
fn cantor_convert<const UNDO: bool, F: BinaryField>(values: &mut [F], m: usize) {
    if m < 2 {
        return;
    }
    let levels = (m - 1).ilog2() as usize + 1;
    for level in 0..levels {
        let k = 1 << if UNDO { level } else { levels - 1 - level };
        // At this height each 2k-bit group splits at its kth bit. All
        // earlier groups act as interleaved columns for the current one.
        for step in 0..m {
            let i = if UNDO { step } else { m - 1 - step };
            if i & k == 0 {
                continue;
            }
            // Divide by a Frobenius power of the binomial. The lower term
            // lies 'gap' places above the start of the block.
            let half = 1 << i;
            let gap = half >> k;
            for block in values.chunks_exact_mut(2 * half) {
                let (lo, hi) = block.split_at_mut(half);
                if !UNDO {
                    let (a, b) = hi.split_at_mut(half - gap);
                    xor(&mut a[..gap], b);
                }
                xor(&mut lo[gap..], &hi[..half - gap]);
                if UNDO {
                    let (a, b) = hi.split_at_mut(half - gap);
                    xor(&mut a[..gap], b);
                }
            }
        }
    }
}

#[inline]
fn xor<F: BinaryField>(dst: &mut [F], src: &[F]) {
    for (x, &y) in dst.iter_mut().zip(src) {
        *x += y;
    }
}
