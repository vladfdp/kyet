//! Two adjacent butterfly layers with byte-subfield factors.

use super::TowerButterflies;
use crate::{Tower8, Tower64, Tower128};

#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
#[allow(unsafe_code)]
mod neon;

#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
use neon as backend;

#[cfg(not(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
)))]
mod scalar;

#[cfg(not(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
)))]
use scalar as backend;

/// A pair of radix-two butterfly layers on full-width tower words.
///
/// Make one triple of public byte factors per block with
/// [`TowerButterflies::prepare_radix4`]. For `k` triples and `n` values,
/// divide the values into `k` consecutive blocks. Split each block into
/// four equal consecutive quarters `a,b,c,d`. Treat the triples in order.
/// For each position within a quarter, the forward pass applies
///
/// 1. a parent butterfly to `(a,c)` and to `(b,d)`,
/// 2. a left butterfly to `(a,b)` and a right butterfly to `(c,d)`.
///
/// Each butterfly updates `x += factor * y` then `y += x`. The inverse
/// reverses the order of all updates. Each [`Tower8`] factor multiplies
/// every byte of the larger field word independently, by the recursive
/// tower embedding. The NEON implementation packs the products into
/// three pairs of register tables. Coefficients never index memory
/// tables. No path promises constant-time execution.
#[derive(Clone, Copy)]
pub struct TowerRadix4([backend::Map; 3]);

impl TowerButterflies {
    /// Packs the public factors for a single [`TowerRadix4`] block.
    ///
    /// The result is independent of this table and needs no allocation.
    /// On little-endian AArch64 with NEON its size is 96 bytes.
    #[inline]
    pub fn prepare_radix4(&self, parent: Tower8, left: Tower8, right: Tower8) -> TowerRadix4 {
        TowerRadix4([parent, left, right].map(|x| backend::Map::new(self, x)))
    }
}

macro_rules! passes {
    ($field:ty,$forward:ident,$inverse:ident,$pass:ident) => {
        impl TowerRadix4 {
            /// Applies the two forward layers in place without allocation.
            ///
            /// Panics before writing unless both slice lengths are positive
            /// powers of two with at least four values per factor triple.
            #[inline]
            pub fn $forward(values: &mut [$field], factors: &[Self]) {
                Self::validate(values.len(), factors.len());
                backend::$pass::<false>(values, factors);
            }

            /// Reverses the two layers in place without allocation.
            ///
            /// Panics before writing unless both slice lengths are positive
            /// powers of two with at least four values per factor triple.
            #[inline]
            pub fn $inverse(values: &mut [$field], factors: &[Self]) {
                Self::validate(values.len(), factors.len());
                backend::$pass::<true>(values, factors);
            }
        }
    };
}

impl TowerRadix4 {
    #[inline]
    fn validate(n: usize, k: usize) {
        assert!(n.is_power_of_two() && k.is_power_of_two() && n / 4 >= k);
    }
}

passes!(Tower64, forward64, inverse64, pass64);
passes!(Tower128, forward128, inverse128, pass128);

/// A final layer of adjacent butterflies with one common upper byte.
///
/// For each triple in order, use the left and right [`Tower8`] factors
/// as the low bytes of the multipliers for two consecutive pairs of
/// tower words. The parent factor is unused. Multipliers in the first
/// half have upper byte zero, and those in the second half share the
/// public upper byte supplied to [`TowerButterflies::prepare_tail`].
///
/// The two bytes encode a [`crate::Tower16`] factor in packed tower
/// coordinates. Each butterfly updates `x += factor*y` then `y += x`.
/// Inverse butterflies reverse the updates. Neither operation allocates
/// or indexes memory by coefficient values. No timing guarantee applies.
#[derive(Clone, Copy)]
pub struct TowerTail(backend::Map);

impl TowerButterflies {
    /// Packs a shared public upper byte for a [`TowerTail`] without allocating.
    ///
    /// Panics unless `z * v = 1` where `z` is the generator of [`Tower8`],
    /// the element with packed bits `0x10`. This restriction makes the
    /// diagonal correction on odd bytes the identity.
    pub fn prepare_tail(&self, v: Tower8) -> TowerTail {
        use crate::Field;
        assert_eq!(v * Tower8::from_bits(0x10).unwrap(), Tower8::ONE);
        TowerTail(backend::Map::new(self, v))
    }
}

macro_rules! tails {
    ($field:ty,$forward:ident,$inverse:ident,$pass:ident) => {
        impl TowerTail {
            /// Applies the final layer in place without allocation.
            ///
            /// Panics before writing unless there is a positive even
            /// number of triples with exactly four words per triple.
            #[inline]
            pub fn $forward(&self, values: &mut [$field], factors: &[TowerRadix4]) {
                self.$pass::<false>(values, factors);
            }

            /// Reverses the final layer in place without allocation.
            ///
            /// Panics before writing unless there is a positive even
            /// number of triples with exactly four words per triple.
            #[inline]
            pub fn $inverse(&self, values: &mut [$field], factors: &[TowerRadix4]) {
                self.$pass::<true>(values, factors);
            }

            #[inline]
            fn $pass<const INV: bool>(&self, values: &mut [$field], factors: &[TowerRadix4]) {
                let k = factors.len();
                assert!(k > 0 && k.is_multiple_of(2) && k.checked_mul(4) == Some(values.len()));
                let (x, y) = values.split_at_mut(values.len() / 2);
                let (l, r) = factors.split_at(k / 2);
                backend::$pass::<INV, false>(x, l, self.0);
                backend::$pass::<INV, true>(y, r, self.0);
            }
        }
    };
}

tails!(Tower64, forward64, inverse64, tail64);
tails!(Tower128, forward128, inverse128, tail128);
