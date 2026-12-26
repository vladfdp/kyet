//! Experimental evaluation by two smaller equality tables.

use crate::{
    Coordinate, Error, MetalBatch, MetalContext,
    batch::{collect_host, host_vector},
    dispatch::{Buffer, Job},
    fold::coordinates,
};
use kyet_field::{Binary64, Field, Quadratic128};
use std::rc::Rc;

/// Reusable equality weights for one point, split after the lowest `k` bits.
///
/// The low weights occupy shared Metal storage. The high weights stay on the
/// CPU. Only the creating context may evaluate with these weights.
pub struct Factor {
    owner: Rc<()>,
    pub(crate) low: Buffer,
    pub(crate) high: Vec<[u64; 2]>,
    pub(crate) columns: usize,
}

impl Factor {
    /// Returns the combined logical size of both weight arrays in bytes.
    pub fn bytes(&self) -> usize {
        16 * (self.columns + self.high.len())
    }

    pub(crate) fn validate_owner(&self, gpu: &MetalContext) -> Result<(), Error> {
        if !Rc::ptr_eq(&gpu.identity, &self.owner) {
            return Err(Error::Context);
        }
        Ok(())
    }

    // Consume every row once, in table-major order, after the GPU wait.
    pub(crate) fn finish_rows(&self, dots: &Buffer) -> Result<Vec<Quadratic128>, Error> {
        collect_host(dots.words().chunks_exact(2 * self.high.len()).map(|table| {
            table.chunks_exact(2).zip(&self.high).fold(
                Quadratic128::ZERO,
                |acc, (value, weight)| {
                    acc + Quadratic128::decode(value) * Quadratic128::decode(weight)
                },
            )
        }))
    }
}

// Build the one-product equality expansion directly in its final storage.
// In characteristic two, the zero child of w is w + wr and the one child
// is wr. Each new bit is more significant than all previously bound bits.
pub(crate) fn expand(point: &[Quadratic128], out: &mut [[u64; 2]]) {
    out[0] = coordinates(Quadratic128::ONE);
    for (bit, &r) in point.iter().enumerate() {
        let size = 1 << bit;
        let (zero, one) = out[..2 * size].split_at_mut(size);
        for (lo, hi) in zero.iter_mut().zip(one) {
            let parent = Quadratic128::decode(lo);
            let child = parent * r;
            *lo = coordinates(parent + child);
            *hi = coordinates(child);
        }
    }
}

impl MetalContext {
    /// Builds both factors of the Boolean-cube equality weights on the CPU.
    ///
    /// For `n = point.len()`, storage is `16 * (2^k + 2^(n-k))` bytes.
    /// The low factor binds the first `k` coordinates in least-significant-bit
    /// order. An empty factor contains the single weight one. Returns
    /// [`Error::Shape`] if `k > n`, `n > 31`, or either factor has more than
    /// 20 variables. Returns [`Error::Allocation`] if reservation fails.
    pub fn prepare_factor(&self, point: &[Quadratic128], k: usize) -> Result<Factor, Error> {
        if k > point.len() || point.len() > 31 || k > 20 || point.len() - k > 20 {
            return Err(Error::Shape);
        }
        let low = self.alloc(16 << k, false)?;
        self.fill_factor(point, k, low)
    }

    // The caller supplies exactly one column per low weight. Short-lived
    // factors can use pooled storage without changing the prepared API.
    pub(crate) fn fill_factor(
        &self,
        point: &[Quadratic128],
        k: usize,
        mut low: Buffer,
    ) -> Result<Factor, Error> {
        let columns = 1usize << k;
        let rows = 1usize << (point.len() - k);
        debug_assert_eq!(low.bytes(), 16 * columns);
        let mut high = host_vector(rows)?;
        high.resize(rows, [0; 2]);
        expand(&point[..k], low.words_mut().as_chunks_mut::<2>().0);
        expand(&point[k..], &mut high);
        Ok(Factor {
            owner: self.identity.clone(),
            low,
            high,
            columns,
        })
    }

    /// Evaluates each table at one shared point, building fresh weights.
    ///
    /// The point must match the number of variables. See [`Self::prepare_factor`]
    /// for the split limits and [`Self::evaluate_factor_prepared`] for scratch
    /// costs. The input batch is preserved, including on failure.
    pub fn evaluate_factor(
        &mut self,
        batch: &MetalBatch<Binary64>,
        point: &[Quadratic128],
        k: usize,
    ) -> Result<Vec<Quadratic128>, Error> {
        self.validate(batch)?;
        if batch.len.ilog2() as usize != point.len() {
            return Err(Error::Shape);
        }
        let factor = self.prepare_factor(point, k)?;
        self.evaluate_factor_prepared(batch, &factor)
    }

    /// Returns one evaluation per table using previously prepared weights.
    ///
    /// For input index `i + 2^k * j`, the interpolation weight is the product
    /// of low weight `i` and high weight `j`. A single Metal dispatch computes
    /// the low dot products. The CPU waits once, then applies the high weights.
    /// For `B` tables, the shared pool supplies `16 * B * 2^(n-k)` bytes and
    /// the returned vector holds `16 * B` bytes. No input storage is consumed.
    ///
    /// Rejects foreign contexts, mismatched dimensions and unsupported grids.
    /// Returns [`Error::Allocation`] on failure to reserve scratch or output.
    pub fn evaluate_factor_prepared(
        &mut self,
        batch: &MetalBatch<Binary64>,
        factor: &Factor,
    ) -> Result<Vec<Quadratic128>, Error> {
        self.validate(batch)?;
        factor.validate_owner(self)?;
        let rows = factor.high.len();
        if batch.len != factor.columns * rows {
            return Err(Error::Shape);
        }
        let (width, limit) = self.geometry("factor_dot")?;
        // Each group contains exactly one full SIMD group. All XOR peers
        // fit in the shuffle index and visit disjoint rows of the batch.
        if !width.is_power_of_two() || width > limit || width > u16::MAX as usize {
            return Err(Error::Limit);
        }
        // pack bounds the total element count by u32::MAX. Therefore
        // row * columns + column fits the shader's 32-bit subscript.
        let count = batch.count * rows;
        let threads = count.checked_mul(width).ok_or(Error::Limit)?;
        if threads > u32::MAX as usize {
            return Err(Error::Limit);
        }
        let dots = self.take(16 * count, false)?;
        let shape = factor.columns as u64 | (width as u64) << 32;
        self.submit(&[Job {
            name: "factor_dot",
            buffers: [Some(&batch.buffer), Some(&dots), Some(&factor.low)],
            params: &[shape],
            threads,
            group: width,
        }])?;
        let results = factor.finish_rows(&dots);
        self.recycle(dots);
        results
    }
}
