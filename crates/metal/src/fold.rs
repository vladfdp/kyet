use crate::{Error, MetalBatch, MetalContext, dispatch::Job};
use kyet_field::{Binary64, Quadratic128};

pub(crate) fn coordinates(r: Quadratic128) -> [u64; 2] {
    let (a, b) = r.into_components();
    [a.to_bits(), b.to_bits()]
}

impl MetalContext {
    /// Binds bit zero of each table, preserving the input.
    ///
    /// The result uses one same-size allocation and half as many entries.
    /// Returns `None` for constants and rejects batches from other contexts.
    pub fn fold_ext(
        &mut self,
        batch: &MetalBatch<Binary64>,
        r: Quadratic128,
    ) -> Result<Option<MetalBatch<Quadratic128>>, Error> {
        self.reference(batch, r, false)
    }

    /// Compares the two fixed-access reference limb layouts on a preserved batch.
    pub fn reference(
        &mut self,
        batch: &MetalBatch<Binary64>,
        r: Quadratic128,
        wide: bool,
    ) -> Result<Option<MetalBatch<Quadratic128>>, Error> {
        self.validate(batch)?;
        if batch.len == 1 {
            return Ok(None);
        }
        let output = self.take(batch.capacity_bytes(), false)?;
        self.submit(&[Job {
            name: if wide { "fold_ref64" } else { "fold_ref32" },
            buffers: [Some(&batch.buffer), Some(&output), None],
            params: &coordinates(r),
            threads: batch.count * batch.len / 2,
            group: 0,
        }])?;
        Ok(Some(self.batch(output, batch.count, batch.len / 2)))
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn full_reduction() {
    let mut gpu = MetalContext::new().unwrap();
    let mut input = gpu.alloc(48, false).unwrap();
    input
        .words_mut()
        .copy_from_slice(&[0, 1, 0, 1 << 62, 0, 1 << 63]);
    let output = gpu.alloc(48, false).unwrap();
    gpu.submit(&[Job {
        name: "reduce_probe",
        buffers: [Some(&input), Some(&output), None],
        params: &[],
        threads: 3,
        group: 0,
    }])
    .unwrap();
    assert_eq!(
        output.words(),
        [0x1b, 0, 0xc00000000000005a, 0, 0x80000000000000af, 0]
    );
}

impl MetalContext {
    /// Binds the first variable using spaced-bit Karatsuba on a preserved batch.
    /// Uses a disjoint allocation with the same byte length, or none for constants.
    pub fn karatsuba(
        &mut self,
        batch: &MetalBatch<Binary64>,
        r: Quadratic128,
    ) -> Result<Option<MetalBatch<Quadratic128>>, Error> {
        self.validate(batch)?;
        if batch.len == 1 {
            return Ok(None);
        }
        let output = self.take(batch.capacity_bytes(), false)?;
        self.submit(&[Job {
            name: "fold_kara",
            buffers: [Some(&batch.buffer), Some(&output), None],
            params: &coordinates(r),
            threads: batch.count * batch.len / 2,
            group: 0,
        }])?;
        Ok(Some(self.batch(output, batch.count, batch.len / 2)))
    }
}
