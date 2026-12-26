//! Evaluation of multilinear tables whose Boolean entries are already packed.

use crate::{Coordinate, Error, Factor, MetalContext, batch::collect_host, dispatch::Job};
use kyet_field::{Field, Quadratic128};

const LOW_BITS: usize = 10;
const COLUMNS: usize = 1 << LOW_BITS;
const WORDS_PER_ROW: usize = COLUMNS / u32::BITS as usize;

/// Evaluates packed Boolean tables using fresh weights in ordinary CPU memory.
///
/// Accepts complete tables of 10 to 26 variables in the format of
/// [`MetalContext::evaluate_packed`]. No device or context is required.
/// With `panels` enabled, up to four rows share each low weight. Otherwise each row is accumulated separately.
/// Both modes visit the same weights regardless of the input bits.
///
/// For `n` variables the two weight vectors occupy `16 * (1024 + 2^(n-10))`
/// bytes, in addition to the result vector and at most 96 bytes of local
/// accumulator and input arrays. Invalid shapes return [`Error::Shape`].
/// The input limit matches the GPU path. Reservation failures return
/// [`Error::Allocation`].
pub fn evaluate_packed_cpu(
    words: &[u32],
    point: &[Quadratic128],
    panels: bool,
) -> Result<Vec<Quadratic128>, Error> {
    if !(LOW_BITS..=26).contains(&point.len()) {
        return Err(Error::Shape);
    }
    let rows = 1usize << (point.len() - LOW_BITS);
    let table_words = packed_shape(words, COLUMNS, rows)?;
    let mut low = crate::batch::host_vector(2 * COLUMNS)?;
    let mut high = crate::batch::host_vector(rows)?;
    low.resize(2 * COLUMNS, 0);
    high.resize(rows, [0; 2]);
    crate::factor::expand(&point[..LOW_BITS], low.as_chunks_mut::<2>().0);
    crate::factor::expand(&point[LOW_BITS..], &mut high);
    cpu_dots(words, table_words, &low, &high, panels)
}

// Each table has one row per high weight and exactly 32 words per row.
fn packed_shape(words: &[u32], columns: usize, rows: usize) -> Result<usize, Error> {
    if columns != COLUMNS || !(1..=(1 << 16)).contains(&rows) || words.is_empty() {
        return Err(Error::Shape);
    }
    let table_words = rows * WORDS_PER_ROW;
    if !words.len().is_multiple_of(table_words) {
        return Err(Error::Shape);
    }
    if words.len() > u32::MAX as usize {
        return Err(Error::Limit);
    }
    Ok(table_words)
}

impl Factor {
    pub(crate) fn packed_shape(&self, words: &[u32]) -> Result<usize, Error> {
        packed_shape(words, self.columns, self.high.len())
    }

    /// Evaluates packed Boolean tables on the CPU using both prepared factors.
    ///
    /// Uses the format and split of [`MetalContext::evaluate_packed`].
    /// Each bit masks its low weight in fixed order. Only one low dot product
    /// is live at a time. No dense table, intermediate vector or GPU dispatch
    /// is required. Allocates one returned scalar per table.
    pub fn evaluate_packed_cpu(&self, words: &[u32]) -> Result<Vec<Quadratic128>, Error> {
        let table_words = self.packed_shape(words)?;
        cpu_dots(words, table_words, self.low.words(), &self.high, false)
    }

    /// Evaluates packed Boolean tables on the CPU, sharing low weights across rows.
    ///
    /// Uses the format, split and shape checks of [`Self::evaluate_packed_cpu`].
    /// Each panel groups four consecutive 1,024-bit rows within one table, or
    /// all rows when the table has only one or two. Accesses are independent
    /// of the input bits. The three local arrays use 24 bytes per panel row,
    /// at most 96 bytes. Only the returned scalar vector is heap allocated.
    pub fn evaluate_panels_cpu(&self, words: &[u32]) -> Result<Vec<Quadratic128>, Error> {
        let table_words = self.packed_shape(words)?;
        cpu_dots(words, table_words, self.low.words(), &self.high, true)
    }
}

// Host-only and Metal-backed factors have identical low-first coordinates.
fn cpu_dots(
    words: &[u32],
    table_words: usize,
    low: &[u64],
    high: &[[u64; 2]],
    panels: bool,
) -> Result<Vec<Quadratic128>, Error> {
    let weights = low.as_chunks::<64>().0;
    if panels {
        // The high factor has power-of-two length. These panels cover
        // every row exactly, without padding or a separate remainder pass.
        return match high.len() {
            1 => panel_dots::<1>(words, table_words, weights, high),
            2 => panel_dots::<2>(words, table_words, weights, high),
            _ => panel_dots::<4>(words, table_words, weights, high),
        };
    }
    collect_host(words.chunks_exact(table_words).map(|table| {
        let mut result = Quadratic128::ZERO;
        for (row, weight) in table.chunks_exact(WORDS_PER_ROW).zip(high) {
            let mut sum = [0u64; 2];
            for (&word, block) in row.iter().zip(weights) {
                for bit in 0..32 {
                    let mask = 0u64.wrapping_sub(u64::from((word >> bit) & 1));
                    sum[0] ^= block[2 * bit] & mask;
                    sum[1] ^= block[2 * bit + 1] & mask;
                }
            }
            result += Quadratic128::decode(&sum) * Quadratic128::decode(weight);
        }
        result
    }))
}

// One block holds the 32 two-coordinate weights for a word. Keep the two
// XOR chains separate so adjacent lanes can use the same weight together.
fn panel_dots<const N: usize>(
    words: &[u32],
    table_words: usize,
    low: &[[u64; 64]],
    high: &[[u64; 2]],
) -> Result<Vec<Quadratic128>, Error> {
    let high_panels = high.as_chunks::<N>().0;
    collect_host(words.chunks_exact(table_words).map(|table| {
        let rows = table.as_chunks::<WORDS_PER_ROW>().0;
        let mut result = Quadratic128::ZERO;
        for (panel, weights) in rows.as_chunks::<N>().0.iter().zip(high_panels) {
            let mut a = [0u64; N];
            let mut b = [0u64; N];
            for (column, block) in low.iter().enumerate() {
                let lanes: [u64; N] = std::array::from_fn(|i| u64::from(panel[i][column]));
                for bit in 0..32 {
                    let flag = 1u64 << bit;
                    let lo = block[2 * bit];
                    let hi = block[2 * bit + 1];
                    for i in 0..N {
                        let mask = 0u64.wrapping_sub(u64::from(lanes[i] & flag != 0));
                        a[i] ^= lo & mask;
                        b[i] ^= hi & mask;
                    }
                }
            }
            for i in 0..N {
                let dot = Quadratic128::decode(&[a[i], b[i]]);
                result += dot * Quadratic128::decode(&weights[i]);
            }
        }
        result
    }))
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
        // Share every weight across 16 rows once there are enough rows
        // to keep the smaller grid busy. Small inputs need more lanes.
        if words.len() >= 1 << 19 {
            return self.evaluate_bits_variant(words, factor, 1);
        }
        self.evaluate_packed_wide(words, factor)
    }

    /// Evaluates packed tables with one complete SIMD group per 1,024 bits.
    ///
    /// Uses the format, shape checks and storage of [`Self::evaluate_packed_prepared`].
    /// This keeps the original 32-lane schedule available for comparisons.
    pub fn evaluate_packed_wide(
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
