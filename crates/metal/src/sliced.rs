//! Evaluation of 32 Boolean multilinear tables per bit-sliced panel.

use crate::{Coordinate, Error, Factor, MetalContext, batch::host_vector, dispatch::Job};
use kyet_field::{Field, Quadratic128};

const TABLES: usize = 32;
const LOW_BITS: usize = 10;
const COLUMNS: usize = 1 << LOW_BITS;
const GROUP: usize = 8 * TABLES;

impl Factor {
    // A panel covers 32 tables, one word per Boolean-cube position.
    fn sliced_output(&self, words: &[u32]) -> Result<Vec<Quadratic128>, Error> {
        let panel = COLUMNS * self.high.len();
        if self.columns != COLUMNS
            || self.high.len() > (1 << 16)
            || words.is_empty()
            || !words.len().is_multiple_of(panel)
        {
            return Err(Error::Shape);
        }
        if words.len() > u32::MAX as usize {
            return Err(Error::Limit);
        }
        let count = words.len() / panel * TABLES;
        let mut output = host_vector(count)?;
        output.resize(count, Quadratic128::ZERO);
        Ok(output)
    }

    /// Evaluates bit-sliced panels on the CPU using both prepared factors.
    ///
    /// The format and shape checks match [`MetalContext::evaluate_sliced`].
    /// Each word masks one low weight into 32 independent table sums with a
    /// fixed access pattern. Uses 512 bytes of row accumulators in addition
    /// to the input, prepared weights and returned scalar vector.
    pub fn evaluate_sliced_cpu(&self, words: &[u32]) -> Result<Vec<Quadratic128>, Error> {
        let mut output = self.sliced_output(words)?;
        let low = self.low.words().as_chunks::<2>().0;
        let panels = words.chunks_exact(COLUMNS * self.high.len());
        for (panel, results) in panels.zip(output.chunks_exact_mut(TABLES)) {
            for (row, high) in panel.chunks_exact(COLUMNS).zip(&self.high) {
                let mut a = [0u64; TABLES];
                let mut b = [0u64; TABLES];
                for (&word, &[lo, hi]) in row.iter().zip(low) {
                    for lane in 0..TABLES {
                        let mask = 0u64.wrapping_sub(u64::from((word >> lane) & 1));
                        a[lane] ^= lo & mask;
                        b[lane] ^= hi & mask;
                    }
                }
                let weight = Quadratic128::decode(high);
                for lane in 0..TABLES {
                    results[lane] += Quadratic128::decode(&[a[lane], b[lane]]) * weight;
                }
            }
        }
        Ok(output)
    }
}

impl MetalContext {
    /// Evaluates bit-sliced Boolean tables at a shared point of 10 to 26 variables.
    ///
    /// The input contains one or more complete panels of 32 tables each.
    /// In panel `p`, bit `t` of word `p * 2^n + i` holds the value of table
    /// `32 * p + t` at Boolean index `i`. Coordinate zero is its low bit.
    /// Results are in increasing table order. No dense input is materialized.
    ///
    /// Builds both factors with [`Self::prepare_factor`] at split 10. See
    /// [`Self::evaluate_sliced_prepared`] for launch limits and scratch costs.
    pub fn evaluate_sliced(
        &mut self,
        words: &[u32],
        point: &[Quadratic128],
    ) -> Result<Vec<Quadratic128>, Error> {
        if !(LOW_BITS..=26).contains(&point.len())
            || words.is_empty()
            || !words.len().is_multiple_of(1 << point.len())
        {
            return Err(Error::Shape);
        }
        let factor = self.prepare_factor(point, LOW_BITS)?;
        self.evaluate_sliced_prepared(words, &factor)
    }

    /// Evaluates bit-sliced panels using a prepared split at ten low bits.
    ///
    /// Uses the format of [`Self::evaluate_sliced`]. The GPU transposes each
    /// 32-by-32 tile in registers and writes one low dot product per table
    /// and high weight. The CPU waits once and finishes the high dot products.
    /// The shared pool supplies an input copy and one eighth of its size in
    /// partial sums. Each 256-thread group uses 4 KiB of threadgroup storage.
    /// The result vector holds one 16-byte scalar per table.
    ///
    /// Rejects foreign factors, invalid splits and incomplete panels. Returns
    /// [`Error::Limit`] above `u32::MAX` input words or for incompatible group
    /// sizes. Allocation failures return [`Error::Allocation`].
    pub fn evaluate_sliced_prepared(
        &mut self,
        words: &[u32],
        factor: &Factor,
    ) -> Result<Vec<Quadratic128>, Error> {
        factor.validate_owner(self)?;
        let mut output = factor.sliced_output(words)?;
        let (width, limit) = self.geometry("sliced_dot")?;
        if width != TABLES || limit < GROUP {
            return Err(Error::Limit);
        }

        // Every input word is in exactly one group. Thus both the maximum
        // shader index and the number of threads fit the validated u32 size.
        let groups = words.len() / COLUMNS;
        let mut input = self.take(4 * words.len(), false)?;
        let dots = self.take(16 * groups * TABLES, false)?;
        for (dst, &[lo, hi]) in input.words_mut().iter_mut().zip(words.as_chunks::<2>().0) {
            *dst = u64::from(lo) | (u64::from(hi) << 32);
        }
        self.submit(&[Job {
            name: "sliced_dot",
            buffers: [Some(&input), Some(&dots), Some(&factor.low)],
            params: &[],
            threads: GROUP * groups,
            group: GROUP,
        }])?;
        // Each group writes 32 consecutive sums, one per table of the panel.
        let panels = dots.words().chunks_exact(2 * TABLES * factor.high.len());
        for (panel, results) in panels.zip(output.chunks_exact_mut(TABLES)) {
            for (row, high) in panel.chunks_exact(2 * TABLES).zip(&factor.high) {
                let weight = Quadratic128::decode(high);
                for (result, dot) in results.iter_mut().zip(row.chunks_exact(2)) {
                    *result += Quadratic128::decode(dot) * weight;
                }
            }
        }
        self.recycle(input);
        self.recycle(dots);
        Ok(output)
    }
}
