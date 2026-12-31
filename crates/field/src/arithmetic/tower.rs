//! Butterfly operations with a public scalar shared by a batch.

use crate::{Field, Tower8, Tower16};

mod packed;
pub use packed::{TowerRadix4, TowerTail};

#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
#[allow(unsafe_code)]
mod neon;

/// Reusable fixed-factor butterfly operations on [`Tower8`] and [`Tower16`].
///
/// A forward butterfly updates `a += t*b`, then `b += a`. The inverse
/// reverses those updates. The operation applies independently to each pair
/// of corresponding slice entries. Both slices may be empty.
///
/// **Use public factors only.** Factors select table rows and arithmetic
/// shortcuts. The NEON kernel processes 16 entries at a time with register
/// shuffles. The remaining entries and other targets use scalar arithmetic.
/// No operation promises constant-time execution.
pub struct TowerButterflies {
    #[cfg(all(
        target_arch = "aarch64",
        target_feature = "neon",
        target_endian = "little"
    ))]
    nibble: [[[u8; 16]; 2]; 256],
}

impl Default for TowerButterflies {
    /// Constructs the same maps as [`TowerButterflies::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl TowerButterflies {
    /// Prepares the byte maps for any number of butterflies without allocating.
    ///
    /// Little-endian AArch64 with NEON stores 8 KiB inline. The scalar
    /// fallback has zero size.
    pub fn new() -> Self {
        Self {
            #[cfg(all(
                target_arch = "aarch64",
                target_feature = "neon",
                target_endian = "little"
            ))]
            nibble: make_rows(),
        }
    }
}

#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
fn make_rows() -> [[[u8; 16]; 2]; 256] {
    // Multiplication is binary-linear in both arguments. Start with the
    // 8 by 8 products of basis vectors and expand each side by XOR.
    let mut table = [[[0; 16]; 2]; 256];
    for bit in 0..8 {
        let factor = Tower8::from_bits(1 << bit).unwrap();
        let mut basis = [[0; 16]; 2];
        for (j, row) in basis.iter_mut().enumerate() {
            for k in 0..4 {
                let v = Tower8::from_bits(1 << (4 * j + k)).unwrap();
                let product = (factor * v).to_bits();
                for i in 0..1 << k {
                    row[i + (1 << k)] = row[i] ^ product;
                }
            }
        }
        let (low, high) = table.split_at_mut(1 << bit);
        for (src, dst) in low.iter().zip(high) {
            for j in 0..2 {
                for k in 0..16 {
                    dst[j][k] = src[j][k] ^ basis[j][k];
                }
            }
        }
    }
    table
}

macro_rules! butterflies {
    ($field:ty, $forward:ident, $inverse:ident, $apply:ident) => {
        impl TowerButterflies {
            /// Applies a forward butterfly to each pair with public factor `t`.
            ///
            /// Updates `a += t*b` then `b += a` in place without allocation.
            /// Panics before writing if the slice lengths differ.
            #[inline]
            pub fn $forward(&self, a: &mut [$field], b: &mut [$field], t: $field) {
                self.$apply::<false>(a, b, t);
            }

            /// Applies an inverse butterfly to each pair with public factor `t`.
            ///
            /// Updates `b += a` then `a += t*b` in place without allocation.
            /// Panics before writing if the slice lengths differ.
            #[inline]
            pub fn $inverse(&self, a: &mut [$field], b: &mut [$field], t: $field) {
                self.$apply::<true>(a, b, t);
            }

            #[inline]
            fn $apply<const INV: bool>(&self, a: &mut [$field], b: &mut [$field], t: $field) {
                assert_eq!(a.len(), b.len(), "butterfly length mismatch");
                if t.is_zero() {
                    for (x, y) in a.iter().zip(b) {
                        *y += *x;
                    }
                    return;
                }
                if t.is_one() {
                    for (x, y) in a.iter_mut().zip(b) {
                        if INV {
                            *y += *x;
                        }
                        *x += *y;
                        if !INV {
                            *y += *x;
                        }
                    }
                    return;
                }
                #[cfg(all(
                    target_arch = "aarch64",
                    target_feature = "neon",
                    target_endian = "little"
                ))]
                let (a, b) = if a.len() >= 16 {
                    neon::$apply::<INV>(a, b, t, self);
                    (a.as_chunks_mut::<16>().1, b.as_chunks_mut::<16>().1)
                } else {
                    (a, b)
                };
                for (x, y) in a.iter_mut().zip(b) {
                    if INV {
                        *y += *x;
                    }
                    *x += *y * t;
                    if !INV {
                        *y += *x;
                    }
                }
            }
        }
    };
}

butterflies!(Tower8, forward8, inverse8, apply8);
butterflies!(Tower16, forward16, inverse16, apply16);
