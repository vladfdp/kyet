//! Fixed-access degree-128 conversion experiments.

use crate::{Direction, Error, MetalContext, batch::host_vector, dispatch::Job};

impl MetalContext {
    /// Converts complete 128-bit elements by scanning every column in fixed order.
    ///
    /// Inputs and outputs are pairs of words with the low word or constant
    /// coordinate first. This uses a cached 2 KiB basis map, two reusable
    /// shared buffers and one new result vector, each buffer and the result
    /// as large as the input. No constant-time guarantee is made.
    ///
    /// Returns [`Error::Shape`] for a degree-64 direction or a partial element.
    /// Empty input needs no dispatch. Size, allocation and Metal errors propagate.
    pub fn scan128(&mut self, direction: Direction, input: &[u64]) -> Result<Vec<u64>, Error> {
        self.pooled_scan(direction, input, "scan128")
    }

    /// Measures the general fixed scan using the buffer policy of [`Self::scan128`].
    ///
    /// Input order, restrictions, errors and memory costs match [`Self::scan128`].
    /// The kernel is the same one as [`Self::convert_fresh`] with public indexing off.
    pub fn scan128_control(
        &mut self,
        direction: Direction,
        input: &[u64],
    ) -> Result<Vec<u64>, Error> {
        self.pooled_scan(direction, input, "convert")
    }

    fn pooled_scan(
        &mut self,
        direction: Direction,
        input: &[u64],
        name: &'static str,
    ) -> Result<Vec<u64>, Error> {
        if direction.width() != 2 || input.len() % 2 != 0 {
            return Err(Error::Shape);
        }
        if input.is_empty() {
            return Ok(Vec::new());
        }
        if input.len() > u32::MAX as usize {
            return Err(Error::Limit);
        }
        self.prepare_conversion(direction, false)?;
        let bytes = std::mem::size_of_val(input);
        let mut src = self.take(bytes, false)?;
        let dst = self.take(bytes, false)?;
        src.words_mut().copy_from_slice(input);

        // Both shaders overwrite one whole element per thread. The general
        // shader additionally takes width=2 and public=0 in its first uint4.
        let cached = self.basis.take().expect("map prepared above");
        let status = self.submit(&[Job {
            name,
            buffers: [Some(&src), Some(&dst), Some(&cached.2)],
            params: if name == "convert" { &[2, 0] } else { &[] },
            threads: input.len() / 2,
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
