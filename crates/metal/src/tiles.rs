//! Direct low-coordinate folds within one SIMD group and a CPU finish.

use crate::{
    Coordinate, Error, MetalBatch, MetalContext, batch::collect_host, dispatch::Job,
    fold::coordinates,
};
use kyet_field::{Binary64, Quadratic128};

impl MetalContext {
    /// Evaluates a batch with one SIMD dispatch and a dense CPU finish.
    ///
    /// The GPU binds the first `k` coordinates with register shuffles and
    /// spaced-bit Karatsuba products grouped by residue modulo four.
    /// The CPU binds the remaining coordinates after a single wait, using
    /// the same shared output storage. Each input must have `n = point.len()`
    /// variables and `1 <= k <= min(n, 6)`. The result follows table order.
    ///
    /// For `B` tables the shared residual buffer occupies `16 B 2^(n-k)`
    /// bytes in addition to the preserved input. The host result occupies
    /// `16 B` bytes. Parameters occupy `16(k+1)` bytes. A 32-lane pipeline
    /// is required. Foreign batches, invalid shapes and unsupported geometry
    /// return [`Error::Context`], [`Error::Shape`] or [`Error::Limit`].
    /// Allocation, compilation and execution failures propagate to the caller.
    pub fn evaluate_tiles(
        &mut self,
        batch: &MetalBatch<Binary64>,
        point: &[Quadratic128],
        k: usize,
    ) -> Result<Vec<Quadratic128>, Error> {
        self.tile_dispatch(batch, point, k, "tile_grouped")
    }

    /// Evaluates using the same tiled schedule with the original Karatsuba masks.
    ///
    /// This control extracts parity after each integer product. Input shapes,
    /// storage, output order and errors match [`Self::evaluate_tiles`].
    pub fn evaluate_tiles_control(
        &mut self,
        batch: &MetalBatch<Binary64>,
        point: &[Quadratic128],
        k: usize,
    ) -> Result<Vec<Quadratic128>, Error> {
        self.tile_dispatch(batch, point, k, "tile_control")
    }

    fn tile_dispatch(
        &mut self,
        batch: &MetalBatch<Binary64>,
        point: &[Quadratic128],
        k: usize,
        name: &'static str,
    ) -> Result<Vec<Quadratic128>, Error> {
        self.validate(batch)?;
        if batch.len.ilog2() as usize != point.len() || !(1..=6).contains(&k) || k > point.len() {
            return Err(Error::Shape);
        }
        let (width, limit) = self.geometry(name)?;
        if width != 32 || limit < width {
            return Err(Error::Limit);
        }
        // Each table contains whole subgroups of 2^(k-1) pairs. Padding
        // the final SIMD group never mixes real and dummy lanes in a tile.
        let pairs = batch.count * (batch.len / 2);
        let rows = batch.len >> k;
        let mut residual = self.take(16 * rows * batch.count, false)?;
        let mut params = [0u64; 14];
        params[0] = pairs as u64 | (k as u64) << 32;
        for (pair, &r) in params[2..].chunks_exact_mut(2).zip(&point[..k]) {
            pair.copy_from_slice(&coordinates(r));
        }
        self.submit(&[Job {
            name,
            buffers: [Some(&batch.buffer), Some(&residual), None],
            params: &params[..2 * (k + 1)],
            threads: pairs.next_multiple_of(width),
            group: width,
        }])?;
        let results = collect_host(
            residual
                .words_mut()
                .as_chunks_mut::<2>()
                .0
                .chunks_exact_mut(rows)
                .map(|table| finish_tile(table, &point[k..])),
        );
        self.recycle(residual);
        results
    }
}

// CPU writes advance more slowly than reads. At each level pair 2i,2i+1
// has been loaded before writing slot i, which cannot affect a later pair.
fn finish_tile(table: &mut [[u64; 2]], remaining: &[Quadratic128]) -> Quadratic128 {
    let mut count = table.len();
    for &r in remaining {
        count /= 2;
        for i in 0..count {
            let a = Quadratic128::decode(&table[2 * i]);
            let b = Quadratic128::decode(&table[2 * i + 1]);
            table[i] = coordinates(a + (a + b) * r);
        }
    }
    Quadratic128::decode(&table[0])
}
