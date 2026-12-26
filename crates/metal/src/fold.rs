use crate::{
    Error, MetalBatch, MetalContext,
    dispatch::{Buffer, Job},
};
use kyet_field::{Binary64, Quadratic128};
use std::rc::Rc;

pub(crate) fn coordinates(r: Quadratic128) -> [u64; 2] {
    let (a, b) = r.into_components();
    [a.to_bits(), b.to_bits()]
}

/// Mixed-fold pipelines for explicit experiments with public data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kernel {
    /// Masked shift and XOR using two 32-bit limbs.
    Ref32,
    /// Masked shift and XOR using one 64-bit limb.
    Ref64,
    /// Spaced-bit Karatsuba multiplication.
    Kara,
    /// Public differences only. Use 1, 2, 4, 8 or 16 positional rows.
    Window(usize),
    /// Fixed-order scan of the single row.
    Scan,
    /// Public differences only. Distribute the single row across SIMD lanes.
    Shuffle,
}

impl Kernel {
    fn shader(self) -> Result<(&'static str, usize), Error> {
        use Kernel::*;
        Ok(match self {
            Ref32 => ("fold_ref32", 0),
            Ref64 => ("fold_ref64", 0),
            Kara => ("fold_kara", 0),
            Scan => ("fold_scan", 1),
            Shuffle => ("fold_shuffle", 1),
            Window(k) => (
                match k {
                    1 => "fold_win1",
                    2 => "fold_win2",
                    4 => "fold_win4",
                    8 => "fold_win8",
                    16 => "fold_win16",
                    _ => return Err(Error::Shape),
                },
                k,
            ),
        })
    }
}

/// One fixed challenge and its optional positional table, bound to a context.
pub struct Prepared {
    owner: Rc<()>,
    kernel: Kernel,
    challenge: [u64; 2],
    map: Option<Buffer>,
}

impl MetalContext {
    /// Binds bit zero of each table using fixed-access spaced-bit Karatsuba.
    ///
    /// The result uses one same-size allocation and half as many entries.
    /// Returns `None` for constants and rejects batches from other contexts.
    pub fn fold_ext(
        &mut self,
        batch: &MetalBatch<Binary64>,
        r: Quadratic128,
    ) -> Result<Option<MetalBatch<Quadratic128>>, Error> {
        let prepared = self.prepare(Kernel::Kara, r)?;
        self.fold_prepared_public(batch, &prepared, 1, 1, 1)
    }

    /// Builds a reusable mixed-product map of 256 bytes per row.
    /// General products allocate no map. Invalid row counts return an error.
    pub fn prepare(&self, kernel: Kernel, r: Quadratic128) -> Result<Prepared, Error> {
        let (_, rows) = kernel.shader()?;
        let map = if rows == 0 {
            None
        } else {
            let words = crate::window::prepare(r, rows);
            let mut buffer = self.alloc(words.len() * 8, false)?;
            buffer.words_mut().copy_from_slice(&words);
            Some(buffer)
        };
        Ok(Prepared {
            owner: self.identity.clone(),
            kernel,
            challenge: coordinates(r),
            map,
        })
    }

    /// Returns the SIMD width and threadgroup limit for a compiled variant.
    pub fn limits(&mut self, kernel: Kernel) -> Result<(usize, usize), Error> {
        self.geometry(kernel.shader()?.0)
    }

    /// Runs a prepared experiment on public inputs, allocating one output of equal byte size.
    ///
    /// Indexed variants expose the difference of each pair. A public challenge
    /// alone is insufficient. Supply a positive number of SIMD widths per group
    /// and 1, 2 or 4 outputs per thread. Use 1 to 256 repetitions, one for an ordinary fold.
    /// For a dependency chain the two result coordinates become the next pair.
    /// Checks context identity and the argument ranges above for every call.
    /// Constants return `None` without dispatch. Only nonconstant batches need
    /// a pipeline and a threadgroup within its device-specific limit.
    pub fn fold_prepared_public(
        &mut self,
        batch: &MetalBatch<Binary64>,
        prepared: &Prepared,
        widths: usize,
        outputs: usize,
        reps: u32,
    ) -> Result<Option<MetalBatch<Quadratic128>>, Error> {
        self.validate(batch)?;
        if !Rc::ptr_eq(&self.identity, &prepared.owner) {
            return Err(Error::Context);
        }
        if widths == 0 || !matches!(outputs, 1 | 2 | 4) || !(1..=256).contains(&reps) {
            return Err(Error::Shape);
        }
        if batch.len == 1 {
            return Ok(None);
        }
        let (width, limit) = self.limits(prepared.kernel)?;
        let group = width.checked_mul(widths).ok_or(Error::Limit)?;
        if group > limit || (prepared.kernel == Kernel::Shuffle && width < 16) {
            return Err(Error::Limit);
        }
        let count = batch.count * batch.len / 2;
        let mut threads = count.div_ceil(outputs);
        if prepared.kernel == Kernel::Shuffle {
            threads = threads.next_multiple_of(width);
        }
        if threads * outputs > u32::MAX as usize {
            return Err(Error::Limit);
        }
        let output = self.take(batch.capacity_bytes(), false)?;
        let [a, b] = prepared.challenge;
        self.submit(&[Job {
            name: prepared.kernel.shader()?.0,
            buffers: [Some(&batch.buffer), Some(&output), prepared.map.as_ref()],
            params: &[a, b, count as u64 | (outputs as u64) << 32, u64::from(reps)],
            threads,
            group,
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
    /// Consumes the batch and replaces each pair with its folded coordinates.
    ///
    /// The input is consumed even on error. Constants return `None`.
    /// Each thread owns a disjoint 16-byte slot, so no scratch table is needed.
    pub fn fold_ext_owned(
        &mut self,
        batch: MetalBatch<Binary64>,
        r: Quadratic128,
    ) -> Result<Option<MetalBatch<Quadratic128>>, Error> {
        self.validate(&batch)?;
        if batch.len == 1 {
            return Ok(None);
        }
        self.submit(&[Job {
            name: "inplace",
            buffers: [Some(&batch.buffer), None, None],
            params: &coordinates(r),
            threads: batch.count * batch.len / 2,
            group: 0,
        }])?;
        Ok(Some(self.batch(batch.buffer, batch.count, batch.len / 2)))
    }
}
