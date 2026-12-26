//! Evaluation of multilinear tables whose Boolean entries are already packed.

use crate::{Coordinate, Error, Factor, MetalContext, batch::collect_host, dispatch::Job};
use kyet_field::{Field, Quadratic128};

const LOW_BITS: usize = 10;
const COLUMNS: usize = 1 << LOW_BITS;
const WORDS_PER_ROW: usize = COLUMNS / u32::BITS as usize;

impl Factor {
    // Each table has one row per high weight and exactly 32 words per row.
    fn packed_shape(&self, words: &[u32]) -> Result<usize, Error> {
        let table_words = self.high.len() * WORDS_PER_ROW;
        if self.columns != COLUMNS
            || self.high.len() > (1 << 16)
            || words.is_empty()
            || !words.len().is_multiple_of(table_words)
        {
            return Err(Error::Shape);
        }
        if words.len() > u32::MAX as usize {
            return Err(Error::Limit);
        }
        Ok(table_words)
    }

    /// Evaluates packed Boolean tables on the CPU using both prepared factors.
    ///
    /// Uses the format and split of [`MetalContext::evaluate_packed`].
    /// Each bit masks its low weight in fixed order. Only one low dot product
    /// is live at a time. No dense table, intermediate vector or GPU dispatch
    /// is required. Allocates one returned scalar per table.
    pub fn evaluate_packed_cpu(&self, words: &[u32]) -> Result<Vec<Quadratic128>, Error> {
        let table_words = self.packed_shape(words)?;
        let weights = self.low.words().as_chunks::<64>().0;
        collect_host(words.chunks_exact(table_words).map(|table| {
            let mut result = Quadratic128::ZERO;
            for (row, high) in table.chunks_exact(WORDS_PER_ROW).zip(&self.high) {
                let mut sum = [0u64; 2];
                for (&word, block) in row.iter().zip(weights) {
                    for bit in 0..32 {
                        let mask = 0u64.wrapping_sub(u64::from((word >> bit) & 1));
                        sum[0] ^= block[2 * bit] & mask;
                        sum[1] ^= block[2 * bit + 1] & mask;
                    }
                }
                result += Quadratic128::decode(&sum) * Quadratic128::decode(high);
            }
            result
        }))
    }
}

impl MetalContext {
    /// Evaluates packed Boolean tables at a shared point of 10 to 26 variables.
    ///
    /// Tables are consecutive, each using `2^(n-5)` words. Entry `i` occupies
    /// bit `i % 32` of word `i / 32`, least significant bit first. Coordinate
    /// zero selects adjacent bits. Requires at least one complete table.
    ///
    /// Builds fresh weights with [`Self::prepare_factor`] at split 10. See
    /// [`Self::evaluate_packed_prepared`] for launch limits and scratch costs.
    pub fn evaluate_packed(
        &mut self,
        words: &[u32],
        point: &[Quadratic128],
    ) -> Result<Vec<Quadratic128>, Error> {
        if !(LOW_BITS..=26).contains(&point.len())
            || words.is_empty()
            || !words.len().is_multiple_of(1 << (point.len() - 5))
        {
            return Err(Error::Shape);
        }
        let factor = self.prepare_factor(point, LOW_BITS)?;
        self.evaluate_packed_prepared(words, &factor)
    }

    /// Evaluates packed tables using a reusable split after the lowest ten bits.
    ///
    /// The format is specified by [`Self::evaluate_packed`]. The GPU reads a
    /// shared copy of the input and writes a shared 16-byte sum per 128 bytes
    /// of input. The CPU waits once, applies the high weights and returns one
    /// scalar per table. Both shared buffers are eligible for pool reuse.
    ///
    /// Rejects foreign factors, invalid splits and incomplete batches. Returns
    /// [`Error::Limit`] above `u32::MAX` input words or if the pipeline cannot
    /// execute 32-lane SIMD groups. Allocation failures return [`Error::Allocation`].
    pub fn evaluate_packed_prepared(
        &mut self,
        words: &[u32],
        factor: &Factor,
    ) -> Result<Vec<Quadratic128>, Error> {
        factor.validate_owner(self)?;
        factor.packed_shape(words)?;
        let (width, limit) = self.geometry("packed_dot")?;
        if width != WORDS_PER_ROW || width > limit {
            return Err(Error::Limit);
        }

        // Every table has a whole number of 32-word groups. The largest
        // shader index is words.len() - 1, and all byte counts fit usize.
        let mut input = self.take(4 * words.len(), false)?;
        let dots = self.take(16 * (words.len() / WORDS_PER_ROW), false)?;
        for (dst, &[lo, hi]) in input.words_mut().iter_mut().zip(words.as_chunks::<2>().0) {
            *dst = u64::from(lo) | (u64::from(hi) << 32);
        }
        self.submit(&[Job {
            name: "packed_dot",
            buffers: [Some(&input), Some(&dots), Some(&factor.low)],
            params: &[],
            threads: words.len(),
            group: width,
        }])?;
        let results = factor.finish_rows(&dots);
        self.recycle(input);
        self.recycle(dots);
        results
    }
}
