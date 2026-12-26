//! Reuse polynomial-basis arithmetic for the corresponding tower field.

use super::{AdditiveNtt, AdditiveNttError};
use kyet_field::{Binary64, Binary128, BinaryField, Tower64, Tower128};

macro_rules! tower_transforms {
    ($binary:ty, $tower:ty) => {
        impl AdditiveNtt<$binary> {
            /// Evaluates tower coefficients on the tower image of this domain.
            ///
            /// Point `j` is `self.point(j).unwrap().to_tower()`. For a domain
            /// originally in tower coordinates, map every direction and the shift
            /// with `to_binary()` before calling [`Self::new`]. This also maps
            /// each normalized subspace polynomial to the corresponding one.
            ///
            /// Both slices must have exactly `size()` elements. Validation errors
            /// leave both intact. Uses the caller's scratch for the converted
            /// polynomial, with no allocation or input-indexed lookup tables.
            /// The scratch contains the transformed binary values on return.
            pub fn forward_tower(
                &self,
                values: &mut [$tower],
                scratch: &mut [$binary],
            ) -> Result<(), AdditiveNttError> {
                self.tower::<false, false>(values, scratch)
            }

            /// Recovers novel-basis tower coefficients from tower evaluations.
            ///
            /// Inverts [`Self::forward_tower`] with the same domain, length and
            /// scratch conventions. Both slices are checked before writing.
            pub fn inverse_tower(
                &self,
                values: &mut [$tower],
                scratch: &mut [$binary],
            ) -> Result<(), AdditiveNttError> {
                self.tower::<true, false>(values, scratch)
            }

            /// Evaluates **public** tower coefficients with byte-indexed maps.
            ///
            /// Same domain, length and scratch requirements as [`Self::forward_tower`].
            /// Both coordinate changes index tables by input bytes. Use this only
            /// when all coefficients and evaluations are public.
            pub fn forward_tower_public(
                &self,
                values: &mut [$tower],
                scratch: &mut [$binary],
            ) -> Result<(), AdditiveNttError> {
                self.tower::<false, true>(values, scratch)
            }

            /// Interpolates **public** tower values with byte-indexed maps.
            ///
            /// Same domain, length and scratch requirements as [`Self::inverse_tower`].
            /// Both coordinate changes index tables by input bytes. Use this only
            /// when all evaluations and coefficients are public.
            pub fn inverse_tower_public(
                &self,
                values: &mut [$tower],
                scratch: &mut [$binary],
            ) -> Result<(), AdditiveNttError> {
                self.tower::<true, true>(values, scratch)
            }

            fn tower<const INV: bool, const PUBLIC: bool>(
                &self,
                values: &mut [$tower],
                scratch: &mut [$binary],
            ) -> Result<(), AdditiveNttError> {
                self.check(values.len(), 1)?;
                self.check(scratch.len(), 1)?;
                if PUBLIC {
                    for (out, &v) in scratch.iter_mut().zip(values.iter()) {
                        *out = v.to_binary_public();
                    }
                } else {
                    <$tower>::to_binary_slice(values, scratch).unwrap();
                }
                self.run::<INV, _>(
                    scratch,
                    0,
                    1,
                    self.stages.len(),
                    BinaryField::mul_by_constant,
                );
                if PUBLIC {
                    for (out, &v) in values.iter_mut().zip(scratch.iter()) {
                        *out = v.to_tower_public();
                    }
                } else {
                    <$binary>::to_tower_slice(scratch, values).unwrap();
                }
                Ok(())
            }
        }
    };
}

tower_transforms!(Binary64, Tower64);
tower_transforms!(Binary128, Tower128);
