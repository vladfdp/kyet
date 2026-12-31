//! Two-stage tower transforms on small public Cantor domains.

use super::{AdditiveNtt, AdditiveNttError};
use alloc::boxed::Box;
use core::marker::PhantomData;
use kyet_field::{
    Binary64, Binary128, Field, Tower8, Tower64, Tower128, TowerButterflies, TowerRadix4, TowerTail,
};

/// An unshifted Cantor transform in native Tower64 or Tower128 coordinates.
///
/// Use `prepare_tower_bytes` on a binary plan with at most nine canonical
/// Cantor directions. The first eight levels use independent byte
/// coordinates. At 512 points the last layer also mixes adjacent bytes.
/// Both directions use the
/// normalized basis and natural point order of [`AdditiveNtt`].
///
/// This plan owns one packed triple per four points, at most 12 KiB on
/// little-endian AArch64 with NEON, plus one inline upper-byte map.
/// Transform calls require no allocation
/// or scratch buffer. Only the domain must be public. The implementation
/// provides no constant-time guarantee.
///
/// ```
/// use kyet_field::{Binary64, Field, Tower64};
/// use kyet_polynomial::AdditiveNtt;
///
/// let plan = AdditiveNtt::<Binary64>::cantor(4, Binary64::ZERO).unwrap();
/// let prepared = plan.prepare_tower_bytes().unwrap();
/// let mut coefficients = [Tower64::ZERO; 16];
/// coefficients[1] = Tower64::ONE;
/// let original = coefficients;
/// prepared.forward(&mut coefficients).unwrap();
/// assert_eq!(coefficients[7], plan.point(7).unwrap().to_tower());
/// prepared.inverse(&mut coefficients).unwrap();
/// assert_eq!(coefficients, original);
/// ```
pub struct PreparedTowerNtt<T> {
    triples: Box<[TowerRadix4]>,
    log_size: usize,
    tail: Option<TowerTail>,
    field: PhantomData<T>,
}

impl<T> PreparedTowerNtt<T> {
    /// Returns the number of points, from one through 512.
    #[inline]
    pub fn size(&self) -> usize {
        1 << self.log_size
    }

    fn new(log_size: usize, directions: impl Iterator<Item = u16>) -> Self {
        let n = 1 << log_size;
        let mut tail = None;
        let triples: Box<[TowerRadix4]> = if n < 4 {
            Box::new([])
        } else {
            // In a Cantor chain, L^i(beta_j) = beta_(j-i) for j >= i,
            // where L(x) = x² + x. Every stage uses a prefix of one list.
            let mut factors = [Tower8::ZERO; 256];
            let maps = TowerButterflies::new();
            for (i, word) in directions.enumerate() {
                let [lo_byte, hi_byte] = word.to_le_bytes();
                if i == 7 {
                    // Only the last layer reaches beta_8. Every block in
                    // its second half needs the same upper-byte correction.
                    tail = Some(maps.prepare_tail(Tower8::from_bits(hi_byte).unwrap()));
                } else {
                    debug_assert_eq!(hi_byte, 0);
                }
                let beta = Tower8::from_bits(lo_byte).unwrap();
                let (lo, hi) = factors.split_at_mut(1 << i);
                for (d, &s) in hi.iter_mut().zip(lo.iter()) {
                    *d = s + beta;
                }
            }
            (0..n / 4)
                .map(|j| maps.prepare_radix4(factors[j], factors[2 * j], factors[2 * j + 1]))
                .collect()
        };
        Self {
            triples,
            tail,
            log_size,
            field: PhantomData,
        }
    }

    #[inline]
    fn run<const INV: bool>(
        &self,
        values: &mut [T],
        layer: impl Fn(&mut [T], &[TowerRadix4]),
        finish: impl Fn(&TowerTail, &mut [T], &[TowerRadix4]),
    ) -> Result<(), AdditiveNttError>
    where
        T: Field,
    {
        let n = self.size();
        if values.len() != n {
            return Err(AdditiveNttError::LengthMismatch {
                expected: n,
                actual: values.len(),
            });
        }
        let levels = self.log_size.min(8);
        let odd = !levels.is_multiple_of(2);
        if INV && let Some(map) = &self.tail {
            finish(map, values, &self.triples);
        }
        // An odd dimension leaves a zero-twiddle root above all pairs.
        let root = |v: &mut [T]| {
            let (a, b) = v.split_at_mut(n / 2);
            for (x, y) in a.iter().zip(b) {
                *y += *x;
            }
        };
        if !INV && odd {
            root(values);
        }
        for k in 0..levels / 2 {
            let log_blocks = if INV {
                levels - 2 - 2 * k
            } else {
                usize::from(odd) + 2 * k
            };
            layer(values, &self.triples[..1 << log_blocks]);
        }
        if INV && odd {
            root(values);
        }
        if !INV && let Some(map) = &self.tail {
            finish(map, values, &self.triples);
        }
        Ok(())
    }
}

macro_rules! prepare {
    ($binary:ty,$tower:ty,$forward:ident,$inverse:ident) => {
        impl AdditiveNtt<$binary> {
            /// Prepares a scratch-free transform in the corresponding tower field.
            ///
            /// Returns `None` if the shift is nonzero, the domain has more than
            /// 512 points or the directions differ from the canonical Cantor
            /// prefix. Use [`Self::forward_tower`] for other domains.
            /// The domain must be public. The returned plan owns at most
            /// 12 KiB of packed triples and one inline correction. Setup can use an 8 KiB byte table.
            pub fn prepare_tower_bytes(&self) -> Option<PreparedTowerNtt<$tower>> {
                let m = self.basis.len();
                if m > 9 || !self.shift.is_zero() || self.basis != <$binary>::CANTOR_BASIS[..m] {
                    return None;
                }
                // The ninth direction is in GF(2^16), the first eight in GF(256).
                let directions = self.basis.iter().skip(1).map(|&x| {
                    let bits = x.to_tower().to_bits();
                    u16::try_from(bits).unwrap()
                });
                Some(PreparedTowerNtt::new(m, directions))
            }
        }

        impl PreparedTowerNtt<$tower> {
            /// Evaluates normalized tower coefficients in place without scratch.
            ///
            /// Exactly [`Self::size`] entries are required. A length mismatch
            /// leaves the input unchanged.
            #[inline]
            pub fn forward(&self, values: &mut [$tower]) -> Result<(), AdditiveNttError> {
                self.run::<false>(values, TowerRadix4::$forward, TowerTail::$forward)
            }

            /// Interpolates in place in the same order as [`Self::forward`].
            ///
            /// No final scale, allocation or scratch buffer is needed.
            /// A length mismatch leaves the input unchanged.
            #[inline]
            pub fn inverse(&self, values: &mut [$tower]) -> Result<(), AdditiveNttError> {
                self.run::<true>(values, TowerRadix4::$inverse, TowerTail::$inverse)
            }
        }
    };
}

prepare!(Binary64, Tower64, forward64, inverse64);
prepare!(Binary128, Tower128, forward128, inverse128);
