//! Fixed-access dot products for packed Boolean tables.

use crate::{Error, Factor, MetalContext, dispatch::Job};

const LANES: usize = 32;
const COLUMNS: usize = LANES * LANES;

// Convert [word][bit] into [bit][word], preserving the two coordinates.
fn transpose_elements(src: &[u64], dst: &mut [u64]) {
    let source = src.as_chunks::<2>().0;
    for (i, weight) in dst.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        *weight = source[(i % LANES) * LANES + i / LANES];
    }
}

// Transpose the four 32-bit limbs independently in each 32-weight block.
// At each stage exchange one row-index bit with one column-index bit.
// Each u64 mask duplicates the same operation across two 32-bit limbs.
fn transpose_bits(src: &[u64], dst: &mut [u64]) {
    dst.copy_from_slice(src);
    for block in dst.as_chunks_mut::<64>().0 {
        for (shift, mask) in [
            (1, 0x5555_5555_5555_5555u64),
            (2, 0x3333_3333_3333_3333),
            (4, 0x0f0f_0f0f_0f0f_0f0f),
            (8, 0x00ff_00ff_00ff_00ff),
            (16, 0x0000_ffff_0000_ffff),
        ] {
            let stride = 2 * shift;
            for pair in block.chunks_exact_mut(2 * stride) {
                let (low, high) = pair.split_at_mut(stride);
                for (a, b) in low.iter_mut().zip(high) {
                    let exchange = ((*a >> shift) ^ *b) & mask;
                    *a ^= exchange << shift;
                    *b ^= exchange;
                }
            }
        }
    }
}

impl MetalContext {
    /// Evaluates packed Boolean tables using a fixed-access GPU experiment.
    ///
    /// The input format, factor split, shared input copy, partial sums and
    /// CPU finish match [`Self::evaluate_packed_prepared`]. Variants 0 to 3
    /// assign 1, 2, 4 or 8 lanes per 1,024-bit row. Variant 4 computes four
    /// rows per SIMD group and variant 5 uses vector loads in one lane per
    /// row. Variant 6 transposes the weight matrix for adjacent loads and
    /// variant 7 transposes its bits to evaluate via population-count parity.
    /// Variants 8, 9 and 10 share each transposed mask across 2, 4 and 8 rows.
    /// Variants 6 through 10 rebuild 16 KiB of pooled storage inside the call.
    /// Variants 11 and 12 use two lanes per row and share each untransposed
    /// weight across 2 and 4 rows per lane pair, with no extra buffer.
    ///
    /// Rejects foreign factors, incomplete tables, splits other than ten low
    /// bits, and unknown variants. Returns [`Error::Limit`] above `u32::MAX`
    /// words or for incompatible group sizes.
    pub fn evaluate_bits_variant(
        &mut self,
        words: &[u32],
        factor: &Factor,
        variant: usize,
    ) -> Result<Vec<kyet_field::Quadratic128>, Error> {
        factor.validate_owner(self)?;
        factor.packed_shape(words)?;
        let rows = words.len() / LANES;
        let (name, per_group) = match variant {
            0 => ("bitdot_1", 32),
            1 => ("bitdot_2", 16),
            2 => ("bitdot_4", 8),
            3 => ("bitdot_8", 4),
            4 => ("bitdot_rows", 4),
            5 => ("bitdot_vector", 32),
            6 => ("bitdot_transpose", 1),
            7 => ("bitdot_parity", 1),
            8 => ("bitdot_block2", 2),
            9 => ("bitdot_block4", 4),
            10 => ("bitdot_block8", 8),
            11 => ("bitdot_panel2", 32),
            12 => ("bitdot_panel4", 64),
            _ => return Err(Error::Shape),
        };
        let (width, limit) = self.geometry(name)?;
        if width != LANES || width > limit {
            return Err(Error::Limit);
        }

        // Every row contains 32 words. Even the padded grid is at most
        // words.len() threads and all input subscripts fit in a shader uint.
        let mut input = self.take(4 * words.len(), false)?;
        let dots = self.take(16 * rows, false)?;
        for (dst, &[lo, hi]) in input.words_mut().iter_mut().zip(words.as_chunks::<2>().0) {
            *dst = u64::from(lo) | (u64::from(hi) << 32);
        }
        let transposed = if (6..=10).contains(&variant) {
            let mut buffer = self.take(16 * COLUMNS, false)?;
            if variant == 6 {
                transpose_elements(factor.low.words(), buffer.words_mut());
            } else {
                transpose_bits(factor.low.words(), buffer.words_mut());
            }
            Some(buffer)
        } else {
            None
        };
        let shape = [rows as u64];
        self.submit(&[Job {
            name,
            buffers: [
                Some(&input),
                Some(&dots),
                Some(transposed.as_ref().unwrap_or(&factor.low)),
            ],
            params: if matches!(variant, 6 | 7) {
                &[]
            } else {
                &shape
            },
            threads: LANES * rows.div_ceil(per_group),
            group: LANES,
        }])?;
        let results = factor.finish_rows(&dots);
        self.recycle(input);
        self.recycle(dots);
        if let Some(buffer) = transposed {
            self.recycle(buffer);
        }
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transpose_keeps_each_limb_in_place_and_exchanges_row_and_bit() {
        for lane in 0..32 {
            for bit in 0..128 {
                let mut src = [0u64; 64];
                let mut expected = [0u64; 64];
                let mut dst = [0u64; 64];
                src[2 * lane + bit / 64] = 1 << (bit % 64);
                expected[2 * (bit % 32) + bit / 64] = 1 << ((bit / 32 % 2) * 32 + lane);
                transpose_bits(&src, &mut dst);
                assert_eq!(dst, expected);
            }
        }
    }
}
