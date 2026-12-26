//! First-round sumcheck messages for pairs of multilinear tables.

use crate::Error;
use kyet_field::{Binary64, Field};
use kyet_polynomial::MultilinearEvaluationPolynomial as Table;

fn pair_count(count: usize, len: usize) -> Result<usize, Error> {
    if count == 0 || count % 2 != 0 || len < 2 {
        return Err(Error::Shape);
    }
    Ok(count / 2)
}

/// Returns one quadratic sumcheck message per adjacent table pair on the CPU.
///
/// For tables `[A0, B0, A1, B1, ...]`, each result `[c0, c1, c2]` represents
/// `g(X) = c0 + c1 X + c2 X² = sum_z A(X,z) B(X,z)` over all Boolean suffixes
/// `z`. The round variable corresponds to bit zero. The product is taken
/// after extending each factor multilinearly, so the quadratic term matters.
///
/// Send these coefficients before obtaining a shared challenge. Then call
/// `fold_ext` on each original table with that challenge. Transcript handling
/// and subsequent rounds are left to the caller.
///
/// Returns [`Error::Shape`] for empty, odd, constant or unequal-length input.
/// Allocates three field elements per pair and returns [`Error::Allocation`]
/// if the result cannot be reserved.
pub fn product_messages(tables: &[Table<Binary64>]) -> Result<Vec<[Binary64; 3]>, Error> {
    let len = tables.first().ok_or(Error::Shape)?.evaluations().len();
    let count = pair_count(tables.len(), len)?;
    if tables.iter().any(|t| t.evaluations().len() != len) {
        return Err(Error::Shape);
    }
    let mut result = Vec::new();
    result
        .try_reserve_exact(count)
        .map_err(|_| Error::Allocation)?;
    for pair in tables.chunks_exact(2) {
        let mut zero = Binary64::ZERO;
        let mut one = Binary64::ZERO;
        let mut leading = Binary64::ZERO;
        let a = pair[0].evaluations().chunks_exact(2);
        let b = pair[1].evaluations().chunks_exact(2);
        for (u, v) in a.zip(b) {
            zero += u[0] * v[0];
            one += u[1] * v[1];
            leading += (u[0] + u[1]) * (v[0] + v[1]);
        }
        // g(1) = c0 + c1 + c2, with addition its own inverse.
        result.push([zero, zero + one + leading, leading]);
    }
    Ok(result)
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
impl crate::MetalContext {
    /// Returns [`product_messages`] for a resident batch without consuming it.
    ///
    /// The batch must contain nonconstant tables in adjacent pairs. Pass the
    /// unchanged batch to [`Self::fold_ext`] or [`Self::fold_ext_owned`] after
    /// receiving the challenge. This operation waits for the GPU and completes
    /// the XOR of the partial messages on the CPU.
    ///
    /// Each pair needs 24 host output bytes plus 24 shared scratch bytes per
    /// group of up to `8 * SIMD width` Boolean suffixes. Scratch is recycled.
    /// Returns [`Error::Context`] for a foreign batch, [`Error::Shape`] for an
    /// invalid pair layout or [`Error::Limit`] for unrepresentable grids.
    /// Allocation, pipeline and command failures propagate.
    pub fn product_messages(
        &mut self,
        batch: &crate::MetalBatch<Binary64>,
    ) -> Result<Vec<[Binary64; 3]>, Error> {
        use crate::{batch::collect_host, dispatch::Job};

        self.validate(batch)?;
        let pairs = pair_count(batch.count, batch.len)?;
        let (width, limit) = self.geometry("product_round")?;
        if width == 0 || width > limit {
            return Err(Error::Limit);
        }
        let suffixes = batch.len / 2;
        let tiles = suffixes.div_ceil(width.checked_mul(8).ok_or(Error::Limit)?);
        let groups = pairs.checked_mul(tiles).ok_or(Error::Limit)?;
        let threads = groups.checked_mul(width).ok_or(Error::Limit)?;
        // The shader uses uint indices for both the strided loop and output.
        // Batch construction already bounds the input word count by u32::MAX.
        if threads > u32::MAX as usize - suffixes || groups > u32::MAX as usize / 3 {
            return Err(Error::Limit);
        }
        let partials = self.take(groups * 24, false)?;
        self.submit(&[Job {
            name: "product_round",
            buffers: [Some(&batch.buffer), Some(&partials), None],
            params: &[suffixes as u64 | (tiles as u64) << 32],
            threads,
            group: width,
        }])?;
        let messages = collect_host(partials.words().chunks_exact(tiles * 3).map(|row| {
            let mut sum = [0u64; 3];
            for v in row.chunks_exact(3) {
                sum[0] ^= v[0];
                sum[1] ^= v[1];
                sum[2] ^= v[2];
            }
            sum.map(|word| Binary64::from_bits(word).unwrap())
        }));
        self.recycle(partials);
        messages
    }
}
