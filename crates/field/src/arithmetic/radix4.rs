//! Two successive butterfly layers with a shared child offset.

use crate::{Binary64, Binary128, BinaryField, Field};

#[cfg(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon"
))]
#[allow(unsafe_code)]
mod pmull;

#[inline(always)]
fn scalar<const INV: bool, F: Field>([a, b, c, d]: [&mut F; 4], [t, l, r]: [F; 3]) {
    let pair = |x: &mut F, y: &mut F, w: F| {
        if INV {
            *y += *x;
        }
        *x += *y * w;
        if !INV {
            *y += *x;
        }
    };
    if INV {
        pair(a, b, l);
        pair(c, d, r);
    }
    pair(a, c, t);
    pair(b, d, t);
    if !INV {
        pair(a, b, l);
        pair(c, d, r);
    }
}

fn quarters<F>(data: &mut [F]) -> [&mut [F]; 4] {
    let h = data.len() / 4;
    let (left, right) = data.split_at_mut(2 * h);
    let (a, b) = left.split_at_mut(h);
    let (c, d) = right.split_at_mut(h);
    [a, b, c, d]
}

macro_rules! layer {
    ($f:ty,$operation:ident,$stripe:ident) => {
        impl $f {
            /// Applies a layer of radix-four additive butterflies in place.
            ///
            /// Each public factor pair `[t, l]` describes one consecutive block.
            /// Split each block into equal quarters A, B, C, D. Apply the
            /// butterfly `a += w*b; b += a` across corresponding entries
            /// of (A,C) and (B,D) with w=t. Then use w=l on (A,B) and
            /// w=l+delta on (C,D). Requires no scratch allocation.
            ///
            /// # Panics
            ///
            /// Panics before writing if the factor list is empty or the
            /// input length is not divisible by four times its length.
            #[inline]
            pub fn radix4_forward(data: &mut [Self], factors: &[[Self; 2]], delta: Self) {
                Self::radix4::<false>(data, factors, [Self::ZERO; 2], delta);
            }

            /// Reverses [`Self::radix4_forward`] with the same public factors.
            ///
            /// Uses constant scratch and the same length checks.
            ///
            /// # Panics
            ///
            /// Panics before writing if the factor list is empty or the
            /// input length is not divisible by four times its length.
            #[inline]
            pub fn radix4_inverse(data: &mut [Self], factors: &[[Self; 2]], delta: Self) {
                Self::radix4::<true>(data, factors, [Self::ZERO; 2], delta);
            }

            /// Applies [`Self::radix4_forward`] with a shared translation.
            ///
            /// Adds the two public offsets to every factor pair componentwise.
            /// This lets multiple blocks reuse a short table of factors. Uses
            /// constant scratch and the same block layout as the ordinary layer.
            ///
            /// # Panics
            ///
            /// Panics before writing on an empty factor list or if the length
            /// is not divisible by four times the number of factor pairs.
            #[inline]
            pub fn radix4_forward_translated(
                data: &mut [Self],
                factors: &[[Self; 2]],
                offset: [Self; 2],
                delta: Self,
            ) {
                Self::radix4::<false>(data, factors, offset, delta);
            }

            /// Reverses [`Self::radix4_forward_translated`] in constant scratch.
            ///
            /// Uses the same public factors, offset, delta and block layout.
            ///
            /// # Panics
            ///
            /// Panics before writing on an empty factor list or if the length
            /// is not divisible by four times the number of factor pairs.
            #[inline]
            pub fn radix4_inverse_translated(
                data: &mut [Self],
                factors: &[[Self; 2]],
                offset: [Self; 2],
                delta: Self,
            ) {
                Self::radix4::<true>(data, factors, offset, delta);
            }

            /// Applies one pair of additive layers to four disjoint columns.
            ///
            /// Uses the public factors and order of [`Self::radix4_forward`]
            /// for one block, with the quarters supplied as separate slices.
            /// Any equal length is valid, including zero. Uses constant scratch.
            ///
            /// # Panics
            ///
            /// Panics before writing if column lengths differ.
            #[inline]
            pub fn radix4_forward_columns(
                columns: [&mut [Self]; 4],
                factors: [Self; 2],
                delta: Self,
            ) {
                Self::radix4_columns::<false>(columns, factors, delta)
            }

            /// Reverses [`Self::radix4_forward_columns`] for the same public factors.
            ///
            /// Uses constant scratch and accepts empty columns.
            ///
            /// # Panics
            ///
            /// Panics before writing if column lengths differ.
            #[inline]
            pub fn radix4_inverse_columns(
                columns: [&mut [Self]; 4],
                factors: [Self; 2],
                delta: Self,
            ) {
                Self::radix4_columns::<true>(columns, factors, delta)
            }

            #[inline]
            fn radix4_columns<const INV: bool>(
                [a, b, c, d]: [&mut [Self]; 4],
                [t, l]: [Self; 2],
                delta: Self,
            ) {
                assert!(a.len() == b.len() && b.len() == c.len() && c.len() == d.len());
                #[cfg(all(
                    target_arch = "aarch64",
                    target_vendor = "apple",
                    target_feature = "aes",
                    target_feature = "neon"
                ))]
                if size_of::<Self>() == 16 || a.len().is_multiple_of(2) {
                    return pmull::$stripe::<INV>([a, b, c, d], [t, l], delta);
                }
                for (((w, x), y), z) in a.iter_mut().zip(b).zip(c).zip(d) {
                    scalar::<INV, _>([w, x, y, z], [t, l, l + delta]);
                }
            }

            #[inline]
            fn radix4<const INV: bool>(
                data: &mut [Self],
                factors: &[[Self; 2]],
                offset: [Self; 2],
                delta: Self,
            ) {
                assert!(!factors.is_empty() && data.len().is_multiple_of(4 * factors.len()));
                if data.is_empty() {
                    return;
                }
                let h = data.len() / factors.len() / 4;
                #[cfg(all(
                    target_arch = "aarch64",
                    target_vendor = "apple",
                    target_feature = "aes",
                    target_feature = "neon"
                ))]
                if size_of::<Self>() == 16
                    || h.is_multiple_of(2)
                    || (h == 1 && factors.len().is_multiple_of(2))
                {
                    return pmull::$operation::<INV>(data, factors, offset, delta, h);
                }
                for (block, &[t, l]) in data.chunks_exact_mut(4 * h).zip(factors) {
                    let [a, b, c, d] = quarters(block);
                    let (t, l) = (t + offset[0], l + offset[1]);
                    for (((w, x), y), z) in a.iter_mut().zip(b).zip(c).zip(d) {
                        scalar::<INV, _>([w, x, y, z], [t, l, l + delta]);
                    }
                }
            }
        }
    };
}

layer!(Binary64, packed64, stripe64);
layer!(Binary128, packed128, stripe128);

/// Reusable factor storage for radix-four layers over a binary field.
///
/// The parent and left factors form a public pair. Implementations may
/// change their layout to reuse common work across transforms. Packing
/// and unpacking must round trip. Obtain pairs from [`Self::pack_pair`].
/// Storage is backend-specific and has no
/// wire encoding. None of these methods allocates.
pub trait Radix4Field: BinaryField {
    /// The prepared representation of one parent and left pair.
    ///
    /// On Apple AArch64 with AES and NEON, Binary128 stores four
    /// 128-bit columns. All other cases store two scalar field elements.
    type Pair: Copy + Send + Sync;

    /// Prepares one public pair, preserving the parent-first order.
    fn pack_pair(factors: [Self; 2]) -> Self::Pair;

    /// Recovers both factors from the result of [`Self::pack_pair`].
    fn unpack_pair(pair: Self::Pair) -> [Self; 2];

    /// Applies a prepared layer with a public offset added to each pair.
    ///
    /// The block order and butterflies follow [`Binary64::radix4_forward`].
    /// The right factor is the translated left factor plus `delta`.
    ///
    /// # Panics
    ///
    /// Panics before writing when `pairs` is empty or the input length
    /// is not divisible by four times the pair count.
    fn radix4_forward_prepared(
        data: &mut [Self],
        pairs: &[Self::Pair],
        offset: [Self; 2],
        delta: Self,
    );

    /// Reverses [`Self::radix4_forward_prepared`] for the same public factors.
    ///
    /// # Panics
    ///
    /// Panics before writing on the same shape errors as the forward method.
    fn radix4_inverse_prepared(
        data: &mut [Self],
        pairs: &[Self::Pair],
        offset: [Self; 2],
        delta: Self,
    );
}

macro_rules! plain_pairs {
    ($f:ty) => {
        impl Radix4Field for $f {
            type Pair = [Self; 2];
            fn pack_pair(factors: [Self; 2]) -> Self::Pair {
                factors
            }
            fn unpack_pair(pair: Self::Pair) -> [Self; 2] {
                pair
            }
            #[inline]
            fn radix4_forward_prepared(
                data: &mut [Self],
                pairs: &[Self::Pair],
                offset: [Self; 2],
                delta: Self,
            ) {
                Self::radix4_forward_translated(data, pairs, offset, delta);
            }
            #[inline]
            fn radix4_inverse_prepared(
                data: &mut [Self],
                pairs: &[Self::Pair],
                offset: [Self; 2],
                delta: Self,
            ) {
                Self::radix4_inverse_translated(data, pairs, offset, delta);
            }
        }
    };
}
plain_pairs!(Binary64);
#[cfg(not(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_feature = "aes",
    target_feature = "neon"
)))]
plain_pairs!(Binary128);
