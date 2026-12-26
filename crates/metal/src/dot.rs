//! Low-factor dot products with different residue accumulation schedules.

use crate::{Error, Factor, MetalBatch, MetalContext, dispatch::Job};
use kyet_field::{Binary64, Quadratic128};

/// GPU schedules for the low half of a factored multilinear evaluation.
///
/// Each schedule uses fixed weight addresses and accepts arbitrary Binary64
/// evaluations. None makes a constant-time guarantee.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DotKernel {
    /// Combine partial integer products by residue before masking each product.
    Grouped,
    /// Accumulate both coordinates in one SIMD group, masking once per lane.
    Deferred,
    /// Accumulate one coordinate per SIMD group, reading the input twice.
    Split,
}

impl MetalContext {
    /// Evaluates each table using a prepared point and one dot-product dispatch.
    ///
    /// The low weights from [`Self::prepare_factor`] are applied in a
    /// 32-lane SIMD group, or two groups for [`DotKernel::Split`]. The CPU
    /// applies the high weights after a single wait. Like
    /// [`Self::evaluate_factor_prepared`], this preserves the batch and uses
    /// `16 B 2^(n-k)` bytes of reusable shared scratch for `B` tables. The
    /// returned scalars occupy `16 B` bytes in table order.
    ///
    /// Foreign handles return [`Error::Context`], incompatible lengths return
    /// [`Error::Shape`] and unsupported geometry returns [`Error::Limit`].
    /// Allocation, compilation and execution failures propagate to the caller.
    pub fn evaluate_dot(
        &mut self,
        batch: &MetalBatch<Binary64>,
        factor: &Factor,
        mode: DotKernel,
    ) -> Result<Vec<Quadratic128>, Error> {
        self.validate(batch)?;
        factor.validate_owner(self)?;
        let rows = factor.high.len();
        if batch.len != rows * factor.columns {
            return Err(Error::Shape);
        }
        let (name, groups) = match mode {
            DotKernel::Grouped => ("dot_grouped", 1),
            DotKernel::Deferred => ("dot_deferred", 1),
            DotKernel::Split => ("dot_split", 2),
        };
        let (width, limit) = self.geometry(name)?;
        if width != 32 || width > limit {
            return Err(Error::Limit);
        }

        // Every input subscript is below the batch's checked u32 length.
        // The extra SIMD group for Split owns the other 64-bit coordinate.
        let count = batch.count * rows;
        let threads = count.checked_mul(groups * width).ok_or(Error::Limit)?;
        if threads > u32::MAX as usize {
            return Err(Error::Limit);
        }
        let dots = self.take(16 * count, false)?;
        self.submit(&[Job {
            name,
            buffers: [Some(&batch.buffer), Some(&dots), Some(&factor.low)],
            params: &[factor.columns as u64],
            threads,
            group: width,
        }])?;
        let results = factor.finish_rows(&dots);
        self.recycle(dots);
        results
    }
}
