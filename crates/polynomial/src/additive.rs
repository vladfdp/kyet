//! Additive FFTs on affine binary subspaces.

use alloc::vec::Vec;
use core::fmt;
use kyet_field::{Binary64, Binary128, BinaryField, ExtensionField, Field};

mod monomial;
use monomial::Divisor;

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
/// [Lin–Chung–Han additive FFT]: https://arxiv.org/abs/1503.05761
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
}

#[derive(Clone, Debug)]
struct Stage<F> {
    // w_i(shift) and the changes to the twiddle when a block counter increments.
    offset: F,
    deltas: Vec<F>,
    divisor: Divisor<F>,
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

        // At entry to layer i, images[j] = s_i(basis[j]) for j >= i.
        // In characteristic two s_(i+1) = s_i² + s_i(basis[i]) s_i.
        let mut images = basis.to_vec();
        let mut origin = shift;
        let mut stages = Vec::with_capacity(m);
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
            let divisor = Divisor::next(&mut linearized, d, inv);
            stages.push(Stage {
                offset: origin * inv,
                deltas,
                divisor,
            });
            origin *= origin + d;
        }
        Ok(Self {
            basis: basis.to_vec(),
            shift,
            stages,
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
        self.run::<false, _>(values, width, self.stages.len(), |a, b| a * b);
        Ok(())
    }

    /// Interpolates interleaved polynomials with the layout of [`Self::forward_batch`].
    ///
    /// Requires positive `width` and exactly `size() * width` elements.
    /// Validation errors leave the slice intact. No allocation.
    pub fn inverse_batch(&self, values: &mut [F], width: usize) -> Result<(), AdditiveNttError> {
        self.check(values.len(), width)?;
        self.run::<true, _>(values, width, self.stages.len(), |a, b| a * b);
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
        self.run::<false, _>(values, 1, self.stages.len(), E::mul_base);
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
        self.run::<true, _>(values, 1, self.stages.len(), E::mul_base);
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

    fn run<const INVERSE: bool, E: Field>(
        &self,
        values: &mut [E],
        width: usize,
        depth: usize,
        mul: impl Fn(E, F) -> E,
    ) {
        for step in 0..depth {
            let i = if INVERSE { step } else { depth - 1 - step };
            let stage = &self.stages[i];
            let mut t = stage.offset;
            let half = width << i;
            for (j, block) in values.chunks_exact_mut(2 * half).enumerate() {
                if j != 0 {
                    t += stage.deltas[j.trailing_zeros() as usize];
                }
                let (lo, hi) = block.split_at_mut(half);
                if t.is_zero() {
                    for (a, b) in lo.iter().zip(hi) {
                        *b += *a;
                    }
                } else {
                    for (a, b) in lo.iter_mut().zip(hi) {
                        if INVERSE {
                            *b += *a;
                        }
                        *a += mul(*b, t);
                        if !INVERSE {
                            *b += *a;
                        }
                    }
                }
            }
        }
    }
}

impl<F: BinaryField> AdditiveNtt<F> {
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
        self.run::<false, _>(output, 1, k.ilog2() as usize, |a, b| a * b);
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
            self.run::<true, _>(&mut output[..k], 1, depth, |a, b| a * b);
            let (prefix, rest) = output.split_at_mut(k);
            for block in rest.chunks_exact_mut(k) {
                block.copy_from_slice(prefix);
            }
            self.run::<false, _>(output, 1, depth, |a, b| a * b);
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
    ($field:ty, $last:expr) => {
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
                let mut v = <$field>::from_bits($last).unwrap();
                let mut basis = [<$field>::ZERO; <$field>::DEGREE];
                for b in basis.iter_mut().rev() {
                    *b = v;
                    v = v.square() + v;
                }
                Self::new(&basis[..log_size], shift)
            }
        }
    };
}

// Images of Plonky3's final tower directions under kyet's chosen isomorphisms.
// https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/binary-field/src/cantor.rs
cantor!(Binary64, 0xc517_e9c6_e21d_af4c);
cantor!(Binary128, 0x2290_948e_a63c_1979_f88d_ad55_9b9f_e35a);
