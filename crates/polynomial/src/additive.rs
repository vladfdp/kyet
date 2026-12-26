//! Additive FFTs on affine binary subspaces.

use alloc::vec::Vec;
use core::fmt;
use kyet_field::{Binary64, Binary128, BinaryField, ExtensionField};

mod kernel;
mod monomial;
mod small;
mod tower;
use monomial::Divisor;
pub use small::TowerBatchNtt;

/// An invalid additive domain or transform buffer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdditiveNttError {
    /// The dimension exceeds the field degree or the table cannot fit in a slice.
    DomainTooLarge,
    /// The direction at this zero-based position lies in the span of earlier ones.
    DependentDirection(usize),
    /// The number of interleaved polynomials must be positive.
    ZeroWidth,
    /// The buffer has the wrong number of elements.
    LengthMismatch {
        /// The exact number of entries required.
        expected: usize,
        /// The number supplied by the caller.
        actual: usize,
    },
    /// A prefix must have power-of-two length and fit inside the domain.
    InvalidPrefix,
    /// The polynomial has degree at least the domain size.
    DegreeTooHigh,
}

impl fmt::Display for AdditiveNttError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DomainTooLarge => f.write_str("additive domain is too large"),
            Self::DependentDirection(i) => write!(f, "dependent basis direction at index {i}"),
            Self::ZeroWidth => f.write_str("batch width must be positive"),
            Self::LengthMismatch { expected, actual } => {
                write!(f, "expected {expected} elements, received {actual}")
            }
            Self::InvalidPrefix => f.write_str("expected a power-of-two prefix of the domain"),
            Self::DegreeTooHigh => {
                f.write_str("polynomial degree must be less than the domain size")
            }
        }
    }
}

impl core::error::Error for AdditiveNttError {}

/// A reusable [Lin–Chung–Han additive FFT] plan over an affine binary subspace.
///
/// Direction `basis[i]` corresponds to bit `i` of the point index. Point `j` is
/// `shift` plus the directions selected by its set bits. The empty basis gives
/// the singleton `[shift]`.
///
/// Let `s_i(X)` be the monic product of `X - v` over the span of the first
/// `i` directions, and `w_i(X) = s_i(X) / s_i(basis[i])`. **Coefficient j**
/// multiplies the product of `w_i` for the set bits of `j`. This normalized
/// novel basis has one polynomial of each degree from zero through `size()-1`.
/// Use [`Self::evaluate`] for ordinary monomial coefficients.
///
/// Forward and inverse cost `O(n log n)` field operations with no heap scratch.
/// The plan is immutable, independent of input values and safe to share when
/// the field is `Sync`. Field operations can be variable-time.
///
/// [Lin–Chung–Han additive FFT]: https://arxiv.org/abs/1404.3458
///
/// ```
/// use kyet_field::{Binary64 as F, Field};
/// use kyet_polynomial::AdditiveNtt;
///
/// let x = F::from_bits(2).unwrap();
/// let plan = AdditiveNtt::new(&[F::ONE, x], F::ZERO).unwrap();
/// // Here w_1 vanishes at 0 and 1 and equals 1 at x and x+1.
/// let mut a = [F::ZERO, F::ZERO, F::ONE, F::ZERO];
/// let original = a;
/// plan.forward(&mut a).unwrap();
/// assert_eq!(a, [F::ZERO, F::ZERO, F::ONE, F::ONE]);
/// plan.inverse(&mut a).unwrap();
/// assert_eq!(a, original);
/// ```
#[derive(Clone, Debug)]
pub struct AdditiveNtt<F> {
    basis: Vec<F>,
    shift: F,
    stages: Vec<Stage<F>>,
    // Empty on Cantor domains, where conversion uses only binomials.
    divisors: Vec<Divisor<F>>,
}

#[derive(Clone, Debug)]
struct Stage<F> {
    // w_i(shift) and the changes to the twiddle when a block counter increments.
    offset: F,
    deltas: Vec<F>,
}

impl<F: BinaryField> AdditiveNtt<F> {
    /// Builds a plan for the directions in increasing bit order.
    ///
    /// Rejects dimensions above the field degree, unaddressable tables and
    /// linearly dependent directions. Uses quadratic time and storage in
    /// the number of directions, including at most one inversion per stage.
    pub fn new(basis: &[F], shift: F) -> Result<Self, AdditiveNttError> {
        let m = basis.len();
        if m > F::DEGREE
            || m >= usize::BITS as usize
            || core::alloc::Layout::array::<F>(1usize << m).is_err()
        {
            return Err(AdditiveNttError::DomainTooLarge);
        }

        if basis.first() == Some(&F::ONE) && basis.windows(2).all(|p| p[1].square() + p[1] == p[0])
        {
            // On a Cantor chain, s_i(basis[j]) = basis[j-i] for j >= i.
            // In particular every pivot is one, proving independence.
            let mut deltas = Vec::with_capacity(m - 1);
            let mut sum = F::ZERO;
            for &b in &basis[1..] {
                sum += b;
                deltas.push(sum);
            }
            let mut offset = shift;
            let stages = (0..m)
                .map(|i| {
                    let stage = Stage {
                        offset,
                        deltas: deltas[..m - 1 - i].to_vec(),
                    };
                    offset = offset.square() + offset;
                    stage
                })
                .collect();
            return Ok(Self {
                basis: basis.to_vec(),
                shift,
                stages,
                divisors: Vec::new(),
            });
        }

        // At entry to layer i, images[j] = s_i(basis[j]) for j >= i.
        // In characteristic two s_(i+1) = s_i² + s_i(basis[i]) s_i.
        let mut images = basis.to_vec();
        let mut origin = shift;
        let mut stages = Vec::with_capacity(m);
        let mut divisors = Vec::with_capacity(m);
        let mut linearized = alloc::vec![F::ONE];
        for i in 0..m {
            let d = images[i];
            let inv = if d.is_one() {
                F::ONE
            } else {
                d.try_inverse()
                    .ok_or(AdditiveNttError::DependentDirection(i))?
            };
            let mut sum = F::ZERO;
            let mut deltas = Vec::with_capacity(m - i - 1);
            for v in &mut images[i + 1..] {
                // Incrementing the block index toggles one prefix of its bits.
                sum += *v * inv;
                deltas.push(sum);
                *v *= *v + d;
            }
            divisors.push(Divisor::next(&mut linearized, d, inv));
            stages.push(Stage {
                offset: origin * inv,
                deltas,
            });
            origin *= origin + d;
        }
        Ok(Self {
            basis: basis.to_vec(),
            shift,
            stages,
            divisors,
        })
    }

    /// Returns the number of points, always a positive power of two.
    pub fn size(&self) -> usize {
        1 << self.basis.len()
    }

    /// Borrows the ordered directions, starting with the least significant bit.
    pub fn basis(&self) -> &[F] {
        &self.basis
    }

    /// Returns the affine shift, which is also point zero.
    pub fn shift(&self) -> F {
        self.shift
    }

    /// Returns the point at `index`, or `None` if out of range, without allocating.
    pub fn point(&self, mut index: usize) -> Option<F> {
        if index >= self.size() {
            return None;
        }
        let mut point = self.shift;
        while index != 0 {
            point += self.basis[index.trailing_zeros() as usize];
            index &= index - 1;
        }
        Some(point)
    }

    /// Evaluates normalized novel-basis coefficients in place in point order.
    ///
    /// Requires exactly [`Self::size`] entries. A length error leaves them intact.
    pub fn forward(&self, values: &mut [F]) -> Result<(), AdditiveNttError> {
        self.forward_batch(values, 1)
    }

    /// Interpolates in place to normalized novel-basis coefficients.
    ///
    /// Requires exactly [`Self::size`] values in point order. A length error
    /// leaves them intact. No final scaling is necessary.
    pub fn inverse(&self, values: &mut [F]) -> Result<(), AdditiveNttError> {
        self.inverse_batch(values, 1)
    }

    /// Evaluates interleaved polynomials in place, in the same basis as [`Self::forward`].
    ///
    /// Entry `j` of polynomial `c` is at `j * width + c` on input and output.
    /// Requires positive `width` and exactly `size() * width` elements.
    /// Validation errors leave the slice intact. No allocation.
    pub fn forward_batch(&self, values: &mut [F], width: usize) -> Result<(), AdditiveNttError> {
        self.check(values.len(), width)?;
        self.run::<false, _>(
            values,
            0,
            width,
            self.stages.len(),
            BinaryField::mul_by_constant,
        );
        Ok(())
    }

    /// Interpolates interleaved polynomials with the layout of [`Self::forward_batch`].
    ///
    /// Requires positive `width` and exactly `size() * width` elements.
    /// Validation errors leave the slice intact. No allocation.
    pub fn inverse_batch(&self, values: &mut [F], width: usize) -> Result<(), AdditiveNttError> {
        self.check(values.len(), width)?;
        self.run::<true, _>(
            values,
            0,
            width,
            self.stages.len(),
            BinaryField::mul_by_constant,
        );
        Ok(())
    }

    /// Evaluates extension coefficients on the embedded domain using mixed products.
    ///
    /// The normalized basis and order follow [`Self::forward`]. Requires exactly
    /// `size()` elements. A length error leaves them intact. No allocation.
    pub fn forward_ext<E: ExtensionField<F>>(
        &self,
        values: &mut [E],
    ) -> Result<(), AdditiveNttError> {
        self.check(values.len(), 1)?;
        self.run::<false, _>(values, 0, 1, self.stages.len(), E::mul_base);
        Ok(())
    }

    /// Inverts [`Self::forward_ext`] in place using mixed products.
    ///
    /// Requires exactly `size()` elements. A length error leaves them intact.
    /// No allocation or conversion of the table to base-field coordinates.
    pub fn inverse_ext<E: ExtensionField<F>>(
        &self,
        values: &mut [E],
    ) -> Result<(), AdditiveNttError> {
        self.check(values.len(), 1)?;
        self.run::<true, _>(values, 0, 1, self.stages.len(), E::mul_base);
        Ok(())
    }

    fn check(&self, actual: usize, width: usize) -> Result<(), AdditiveNttError> {
        if width == 0 {
            return Err(AdditiveNttError::ZeroWidth);
        }
        let expected = self
            .size()
            .checked_mul(width)
            .ok_or(AdditiveNttError::DomainTooLarge)?;
        if actual != expected {
            return Err(AdditiveNttError::LengthMismatch { expected, actual });
        }
        Ok(())
    }

    /// Evaluates a shorter novel-basis input as if padded with zeros.
    ///
    /// The input length `k` must be a power of two at most `size()`.
    /// Writes exactly `size()` elements in point order. Validation errors leave
    /// the output intact. Uses `O(n (1 + log k))` operations and no allocation.
    pub fn forward_padded(
        &self,
        coefficients: &[F],
        output: &mut [F],
    ) -> Result<(), AdditiveNttError> {
        let k = coefficients.len();
        self.check_prefix(k, output.len())?;
        // Each skipped high stage would copy its low half into its zero high half.
        for block in output.chunks_exact_mut(k) {
            block.copy_from_slice(coefficients);
        }
        self.run::<false, _>(
            output,
            0,
            1,
            k.ilog2() as usize,
            BinaryField::mul_by_constant,
        );
        Ok(())
    }

    /// Extends values on the first `k` points to all `n = size()` points.
    ///
    /// This systematic Reed–Solomon encoding interpolates a polynomial of degree
    /// below `k` and preserves the message as the first `k` entries. Requires
    /// a power-of-two message length at most `n` and exactly `n` output entries.
    /// Uses `O(n (1 + log k))` operations with no allocation. Validation errors
    /// leave the output intact.
    pub fn extend(&self, message: &[F], output: &mut [F]) -> Result<(), AdditiveNttError> {
        let k = message.len();
        self.check_prefix(k, output.len())?;
        output[..k].copy_from_slice(message);
        if k != output.len() {
            let depth = k.ilog2() as usize;
            // Keep the systematic prefix. Use the first parity block as scratch.
            let parity = &mut output[k..];
            let (coefficients, rest) = parity.split_at_mut(k);
            coefficients.copy_from_slice(message);
            self.run::<true, _>(coefficients, 0, 1, depth, BinaryField::mul_by_constant);
            for block in rest.chunks_exact_mut(k) {
                block.copy_from_slice(coefficients);
            }
            self.run::<false, _>(parity, k, 1, depth, BinaryField::mul_by_constant);
        }
        Ok(())
    }

    fn check_prefix(&self, k: usize, n: usize) -> Result<(), AdditiveNttError> {
        self.check(n, 1)?;
        if !k.is_power_of_two() || k > n {
            return Err(AdditiveNttError::InvalidPrefix);
        }
        Ok(())
    }
}

macro_rules! cantor {
    ($field:ty) => {
        impl AdditiveNtt<$field> {
            /// Builds a plan on the first `log_size` Plonky3-compatible Cantor directions.
            ///
            /// The ordered directions start at one and satisfy `b[i+1]² + b[i+1] = b[i]`.
            /// The choice of roots is fixed by the final direction in the native
            /// polynomial basis. Uses the same dimension checks and asymptotic
            /// storage as [`Self::new`].
            pub fn cantor(log_size: usize, shift: $field) -> Result<Self, AdditiveNttError> {
                if log_size > <$field>::DEGREE {
                    return Err(AdditiveNttError::DomainTooLarge);
                }
                Self::new(&<$field>::CANTOR_BASIS[..log_size], shift)
            }
        }
    };
}

cantor!(Binary64);
cantor!(Binary128);
