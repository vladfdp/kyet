//! Apply fixed coordinate changes to independent field elements.

use crate::{Binary64, Binary128, Tower64, Tower128};

#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
#[allow(unsafe_code)]
mod neon;

macro_rules! convert {
    ($source:ty, $target:ty, $method:ident, $scalar:ident, $kernel:ident) => {
        impl $source {
            /// Writes the same field elements in the destination basis, in order.
            ///
            /// Returns `None` on a length mismatch, leaving the output intact.
            /// Uses constant scratch and no heap allocation. On little-endian
            /// AArch64 with NEON, complete groups of 16 use register shuffles.
            /// Other elements use the scalar column scan. Neither path indexes
            /// a memory table by input bytes.
            pub fn $method(input: &[Self], output: &mut [$target]) -> Option<()> {
                if input.len() != output.len() {
                    return None;
                }
                #[cfg(all(
                    target_arch = "aarch64",
                    target_feature = "neon",
                    target_endian = "little"
                ))]
                let (input, output) = {
                    let (src, rest) = input.as_chunks::<16>();
                    let (dst, tail) = output.as_chunks_mut::<16>();
                    for (a, b) in src.iter().zip(dst) {
                        let words = neon::$kernel(a.map(<$source>::to_bits));
                        // All 64 or 128 bits are meaningful in the destination.
                        *b = words.map(|w| <$target>::from_bits(w).unwrap());
                    }
                    (rest, tail)
                };
                for (out, &x) in output.iter_mut().zip(input) {
                    *out = x.$scalar();
                }
                Some(())
            }
        }
    };
}

convert!(Tower64, Binary64, to_binary_slice, to_binary, tower64);
convert!(Tower128, Binary128, to_binary_slice, to_binary, tower128);
convert!(Binary64, Tower64, to_tower_slice, to_tower, binary64);
convert!(Binary128, Tower128, to_tower_slice, to_tower, binary128);
