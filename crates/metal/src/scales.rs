//! Fixed-access degree-128 scan tuning with a pooled input and output.

use crate::{Direction, Error, MetalContext, batch::host_vector, dispatch::Job};

const VARIANTS: [&str; 18] = [
    "scale_device_1_1",
    "scale_device_1_2",
    "scale_device_1_4",
    "scale_device_4_1",
    "scale_device_4_2",
    "scale_device_4_4",
    "scale_device_8_1",
    "scale_device_8_2",
    "scale_device_8_4",
    "scale_constant_1_1",
    "scale_constant_1_2",
    "scale_constant_1_4",
    "scale_constant_4_1",
    "scale_constant_4_2",
    "scale_constant_4_4",
    "scale_constant_8_1",
    "scale_constant_8_2",
    "scale_constant_8_4",
];

impl MetalContext {
    /// Converts 128-bit values by scanning every column in input-bit order.
    ///
    /// Select `variant = 9 * space + 3 * unroll + fanout`. The zero-based
    /// choices are device or constant map storage, 1, 4 or 8 columns per loop
    /// step, and 1, 2 or 4 elements per thread. The latter share each column
    /// load. Addresses are independent of input values. This makes no
    /// constant-time guarantee.
    ///
    /// The low word or constant coordinate comes first. The operation retains
    /// a 2 KiB map and reuses two shared buffers as large as the input. It
    /// returns a new vector of the same size. Empty input needs no dispatch.
    /// Returns [`Error::Shape`] for a partial element, degree-64 direction or
    /// invalid variant. Size, allocation and Metal errors propagate.
    pub fn scan_variant(
        &mut self,
        direction: Direction,
        input: &[u64],
        variant: usize,
    ) -> Result<Vec<u64>, Error> {
        let &name = VARIANTS.get(variant).ok_or(Error::Shape)?;
        if direction.width() != 2 || !input.len().is_multiple_of(2) {
            return Err(Error::Shape);
        }
        if input.is_empty() {
            return Ok(Vec::new());
        }
        if input.len() > u32::MAX as usize {
            return Err(Error::Limit);
        }
        let count = input.len() / 2;
        let fanout = 1usize << (variant % 3);
        // Padding adds at most three elements to a count below 2^31.
        let threads = count.div_ceil(fanout);
        let bytes = std::mem::size_of_val(input);
        self.prepare_conversion(direction, false)?;
        let mut src = self.take(bytes, false)?;
        let dst = self.take(bytes, false)?;
        src.words_mut().copy_from_slice(input);

        // A 128-bit image has four 32-bit limbs. The shader receives the
        // limb width at dispatch so the long scan stays a runtime loop.
        let cached = self.basis.take().expect("map prepared above");
        let status = self.submit(&[Job {
            name,
            buffers: [Some(&src), Some(&dst), Some(&cached.2)],
            params: &[count as u64 | (32u64 << 32)],
            threads,
            group: 0,
        }]);
        self.basis = Some(cached);
        status?;
        let mut result = host_vector(input.len())?;
        result.extend_from_slice(dst.words());
        self.recycle(src);
        self.recycle(dst);
        Ok(result)
    }
}
