//! Interleaved additive NTTs with prepared byte-field butterflies.

use super::{AdditiveNtt, AdditiveNttError};
use kyet_field::{BinaryField, Tower8, Tower16, TowerButterflies};

/// A borrowed additive NTT plan with reusable byte-field multiplication tables.
///
/// Construct this with `prepare_batch` on an [`AdditiveNtt`] over [`Tower8`]
/// or [`Tower16`]. The directions and shift must be **public** because
/// the twiddles index the table. No constant-time guarantee is provided.
///
/// On little-endian AArch64 with NEON, 8 KiB of inline storage serves
/// all domains and widths for this plan. A vector contains 16 pairs, so
/// widths divisible by 16 avoid partial vectors. A partial vector uses
/// two padded 16-element temporaries. Other targets use scalar
/// arithmetic with no additional table. Transforms do not allocate.
///
/// ```
/// use kyet_field::{Field, Tower16};
/// use kyet_polynomial::AdditiveNtt;
///
/// let basis = [Tower16::ONE, Tower16::from_bits(2).unwrap()];
/// let plan = AdditiveNtt::new(&basis, Tower16::ZERO).unwrap();
/// let prepared = plan.prepare_batch();
/// let mut columns = vec![Tower16::ZERO; 4 * 16];
/// columns[16] = Tower16::ONE; // x in the first of 16 polynomials
/// prepared.forward_batch(&mut columns, 16).unwrap();
/// assert_eq!(columns[32], basis[1]);
/// prepared.inverse_batch(&mut columns, 16).unwrap();
/// assert_eq!(columns[16], Tower16::ONE);
/// ```
pub struct TowerBatchNtt<'a, F> {
    plan: &'a AdditiveNtt<F>,
    products: TowerButterflies,
}

// Pad the last vector to avoid a tail of recursive tower products. Use
// constant-length copies at power-of-two widths and N = 0 for other tails.
#[inline]
fn padded<const N: usize, F: BinaryField>(
    a: &mut [F],
    b: &mut [F],
    apply: impl FnOnce(&mut [F], &mut [F]),
) {
    let len = if N == 0 { a.len() } else { N };
    let mut x = [F::ZERO; 16];
    let mut y = [F::ZERO; 16];
    x[..len].copy_from_slice(a);
    y[..len].copy_from_slice(b);
    apply(&mut x, &mut y);
    a.copy_from_slice(&x[..len]);
    b.copy_from_slice(&y[..len]);
}

impl<F: BinaryField> TowerBatchNtt<'_, F> {
    fn run<const INV: bool>(
        &self,
        values: &mut [F],
        width: usize,
        butterfly: impl Fn(&TowerButterflies, &mut [F], &mut [F], F),
    ) -> Result<(), AdditiveNttError> {
        self.plan.check(values, width)?;
        let stages = &self.plan.stages;
        for step in 0..stages.len() {
            let i = if INV { step } else { stages.len() - 1 - step };
            let stage = &stages[i];
            let half = width << i;
            let mut t = stage.offset;
            for (j, block) in values.chunks_exact_mut(half * 2).enumerate() {
                if j != 0 {
                    t += stage.deltas[j.trailing_zeros() as usize];
                }
                let (a, b) = block.split_at_mut(half);
                let apply = |x: &mut [F], y: &mut [F]| butterfly(&self.products, x, y, t);
                if size_of::<TowerButterflies>() == 0 || half.is_multiple_of(16) {
                    apply(a, b);
                } else {
                    let full = half & !15;
                    let (left, a) = a.split_at_mut(full);
                    let (right, b) = b.split_at_mut(full);
                    if full != 0 {
                        apply(left, right);
                    }
                    match half - full {
                        1 => padded::<1, _>(a, b, apply),
                        2 => padded::<2, _>(a, b, apply),
                        4 => padded::<4, _>(a, b, apply),
                        8 => padded::<8, _>(a, b, apply),
                        _ => padded::<0, _>(a, b, apply),
                    }
                }
            }
        }
        Ok(())
    }
}

macro_rules! batch {
    ($field:ty, $forward:ident, $inverse:ident) => {
        impl AdditiveNtt<$field> {
            /// Prepares reusable [`TowerBatchNtt`] operations for a public domain.
            ///
            /// Borrows the plan and adds an 8 KiB inline table on little-endian
            /// AArch64 with NEON. Other targets use the scalar fallback.
            /// No heap allocation.
            pub fn prepare_batch(&self) -> TowerBatchNtt<'_, $field> {
                TowerBatchNtt {
                    plan: self,
                    products: TowerButterflies::new(),
                }
            }
        }

        impl TowerBatchNtt<'_, $field> {
            /// Evaluates interleaved novel-basis coefficients in place.
            ///
            /// Entry j of polynomial c is at `j * width + c` in both directions.
            /// Requires a positive width and exactly `plan.size() * width` elements.
            /// Errors precede writes. Uses constant scratch and no allocation.
            pub fn forward_batch(
                &self,
                values: &mut [$field],
                width: usize,
            ) -> Result<(), AdditiveNttError> {
                self.run::<false>(values, width, TowerButterflies::$forward)
            }

            /// Interpolates interleaved evaluations in place without final scaling.
            ///
            /// The layout, length checks and scratch costs match
            /// [`Self::forward_batch`]. Errors leave the input unchanged.
            pub fn inverse_batch(
                &self,
                values: &mut [$field],
                width: usize,
            ) -> Result<(), AdditiveNttError> {
                self.run::<true>(values, width, TowerButterflies::$inverse)
            }
        }
    };
}

batch!(Tower8, forward8, inverse8);
batch!(Tower16, forward16, inverse16);
