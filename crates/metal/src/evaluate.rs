//! Known-point evaluation and controlled storage and scheduling experiments.

use crate::{
    Coordinate, Error, MetalBatch, MetalContext,
    batch::{collect_host, host_vector},
    dispatch::{Buffer, Job},
    fold::coordinates,
    schedule::{self, Layout, Op, Pass},
};
use kyet_field::{Binary64, ExtensionField, Quadratic128};
use kyet_polynomial::MultilinearEvaluationPolynomial as Table;

/// Selects a known-point evaluation experiment.
///
/// The default preserves the packed input and runs every coordinate in a
/// separate pass. Explicit fusion requires a borrowed batch and enough
/// coordinates to cover both regions without overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evaluation {
    /// Ownership and arrangement of intermediate tables.
    pub layout: Layout,
    /// Number of trailing coordinates to finish on the CPU, after at least one GPU pass.
    pub remaining: usize,
    /// Bind the first two coordinates together.
    pub early: bool,
    /// Number of final coordinates to combine in a single threadgroup per table (0 to 9).
    pub tail: usize,
    /// Use private intermediates and a separate shared result, with a borrowed GPU-only schedule.
    pub private: bool,
    /// Write directly into a separate shared result even with shared intermediates.
    /// This matches the private experiment's allocation pattern.
    pub separate_output: bool,
}

impl Default for Evaluation {
    fn default() -> Self {
        Self {
            layout: Layout::Borrowed,
            remaining: 0,
            early: false,
            tail: 0,
            private: false,
            separate_output: false,
        }
    }
}

impl MetalContext {
    /// Evaluates each table at the shared point, preserving the batch.
    ///
    /// The point must match the variable count. An empty point embeds
    /// singletons. A batch of up to four 16-variable tables on a 32-lane
    /// pipeline uses one fixed-access dispatch with nine low variables.
    /// The CPU builds the two factors and finishes 128 partials per table.
    /// This uses 8 KiB plus 2 KiB per table of reusable shared storage and
    /// 2 KiB of temporary host weights. Other shapes use ordered GPU folds
    /// with at most 1.5 times the packed input size in additional scratch.
    ///
    /// The result allocates one scalar per table. Invalid context and point
    /// length return [`Error::Context`] and [`Error::Shape`] respectively.
    /// Allocation, pipeline and execution errors propagate without retry.
    pub fn evaluate_ext(
        &mut self,
        batch: &MetalBatch<Binary64>,
        point: &[Quadratic128],
    ) -> Result<Vec<Quadratic128>, Error> {
        if batch.len == 1 << 16 && batch.count <= 4 {
            self.validate(batch)?;
            if point.len() != 16 {
                return Err(Error::Shape);
            }
            let (width, limit) = self.geometry("dot_split")?;
            if width == 32 && width <= limit {
                const K: usize = 9;
                let low = self.take(16 << K, false)?;
                let factor = self.fill_factor(point, K, low)?;
                let result = self.evaluate_dot(batch, &factor, crate::DotKernel::Split);
                self.recycle(factor.low);
                return result;
            }
        }
        self.trial(batch, point, Evaluation::default())
    }

    /// Evaluates ordinary Rust tables at a shared point and recycles the input copy.
    ///
    /// Requires a nonempty slice of equally sized tables with one point
    /// coordinate per variable. This borrows the originals and uses one
    /// shared copy at eight bytes per entry plus the scratch and returned
    /// vector of [`Self::evaluate_ext`]. The copy returns to the context pool
    /// even if evaluation fails. Call [`Self::clear`] to release cached buffers.
    /// Shape, size, allocation and device errors propagate to the caller.
    pub fn evaluate_tables(
        &mut self,
        tables: &[Table<Binary64>],
        point: &[Quadratic128],
    ) -> Result<Vec<Quadratic128>, Error> {
        if tables
            .first()
            .is_none_or(|t| t.evaluations().len().ilog2() as usize != point.len())
        {
            return Err(Error::Shape);
        }
        let batch = self.pack(tables)?;
        let result = self.evaluate_ext(&batch, point);
        self.recycle(batch.buffer);
        result
    }

    /// Consumes the batch and returns one value per table in input order.
    ///
    /// The point must match the variable count. An empty point embeds
    /// singletons. The first pass overwrites the packed pairs and the rest
    /// alternate with at most half the input payload in additional scratch.
    /// The input is consumed even on error.
    pub fn evaluate_ext_owned(
        &mut self,
        batch: MetalBatch<Binary64>,
        point: &[Quadratic128],
    ) -> Result<Vec<Quadratic128>, Error> {
        self.trial_owned(
            batch,
            point,
            Evaluation {
                layout: Layout::Compact,
                ..Default::default()
            },
        )
    }

    /// Evaluates a preserved batch using an experimental borrowed schedule.
    ///
    /// Rejects inconsistent dimensions or storage options. A CPU finish
    /// gathers one residual table at a time after the single command wait.
    pub fn trial(
        &mut self,
        batch: &MetalBatch<Binary64>,
        point: &[Quadratic128],
        config: Evaluation,
    ) -> Result<Vec<Quadratic128>, Error> {
        self.validate(batch)?;
        if config.layout != Layout::Borrowed {
            return Err(Error::Shape);
        }
        self.evaluate_batch(batch, point, config, None)
    }

    /// Evaluates a consumed batch, recycling its storage after completion.
    ///
    /// Use a separate first output, compact alternation or strided writes.
    /// A dimension or configuration error still consumes the input.
    pub fn trial_owned(
        &mut self,
        batch: MetalBatch<Binary64>,
        point: &[Quadratic128],
        config: Evaluation,
    ) -> Result<Vec<Quadratic128>, Error> {
        self.validate(&batch)?;
        if config.layout == Layout::Borrowed {
            return Err(Error::Shape);
        }
        let result = self.evaluate_batch(&batch, point, config, None);
        self.recycle(batch.buffer);
        result
    }

    /// Returns every dispatch output in dense table-major order for testing.
    ///
    /// Consumes the input, requires shared storage, synchronizes after each
    /// pass and allocates a host copy of each live table. A fused dispatch
    /// contributes only its final output. No CPU finish is included.
    pub fn stages(
        &mut self,
        batch: MetalBatch<Binary64>,
        point: &[Quadratic128],
        config: Evaluation,
    ) -> Result<Vec<Vec<Quadratic128>>, Error> {
        self.validate(&batch)?;
        let mut stages = host_vector(batch.len.ilog2() as usize)?;
        let result = self.evaluate_batch(&batch, point, config, Some(&mut stages));
        self.recycle(batch.buffer);
        result.map(|_| stages)
    }

    // Only the two consuming entry points may request writes to buffer zero.
    fn evaluate_batch(
        &mut self,
        batch: &MetalBatch<Binary64>,
        point: &[Quadratic128],
        config: Evaluation,
        snapshots: Option<&mut Vec<Vec<Quadratic128>>>,
    ) -> Result<Vec<Quadratic128>, Error> {
        let separate = config.private || config.separate_output;
        if batch.len.ilog2() as usize != point.len()
            || (separate && (config.layout != Layout::Borrowed || config.remaining != 0))
            || (snapshots.is_some() && config.private)
        {
            return Err(Error::Shape);
        }
        let mut passes = schedule::plan(
            batch.count,
            point.len(),
            config.layout,
            config.remaining,
            config.early,
            config.tail,
        )?;
        let Some(last) = passes.last_mut() else {
            if snapshots.is_some() {
                return Ok(Vec::new());
            }
            return collect_host(
                batch.buffer.words()[..batch.count]
                    .iter()
                    .map(|&word| Quadratic128::embed(Binary64::from_bits(word).unwrap())),
            );
        };
        // Buffers 1 and 2 alternate. Binding 3 here is an allocation index,
        // never a shader argument index. Both storage trials use this result.
        if separate {
            last.dst = 3;
        }
        let mut sizes = [0usize; 4];
        for pass in &passes {
            let bytes = pass.count.checked_mul(16).ok_or(Error::Limit)?;
            sizes[pass.dst] = sizes[pass.dst].max(bytes);
        }
        let mut scratch: [Option<Buffer>; 3] = [None, None, None];
        let result = (|| {
            for i in 1..=3 {
                if sizes[i] != 0 {
                    scratch[i - 1] = Some(self.take(sizes[i], config.private && i != 3)?);
                }
            }
            let buffer = |i: usize| {
                if i == 0 {
                    &batch.buffer
                } else {
                    scratch[i - 1].as_ref().unwrap()
                }
            };
            let args: Vec<_> = passes.iter().map(|&pass| parameters(pass, point)).collect();
            let tail: Vec<_> = point[point.len() - config.tail..]
                .iter()
                .copied()
                .flat_map(coordinates)
                .collect();
            let jobs: Vec<_> = passes
                .iter()
                .zip(&args)
                .map(|(&pass, params)| {
                    let name = match pass.op {
                        Op::Mixed => "fold_kara",
                        Op::InPlace => "inplace",
                        Op::Dense => "dense",
                        Op::Strided => "strided",
                        Op::Early => "early",
                        Op::Tail => "tail",
                    };
                    let is_tail = pass.op == Op::Tail;
                    let width = if is_tail { 1 << config.tail } else { 1 };
                    Job {
                        name,
                        buffers: [
                            Some(buffer(pass.src)),
                            (pass.src != pass.dst).then(|| buffer(pass.dst)),
                            None,
                        ],
                        params: if is_tail { &tail } else { params },
                        threads: pass.count * width,
                        group: if is_tail { width } else { 0 },
                    }
                })
                .collect();

            if let Some(stages) = snapshots {
                for (job, &pass) in jobs.iter().zip(&passes) {
                    self.submit(std::slice::from_ref(job))?;
                    stages.push(collect_host(live(buffer(pass.dst), pass))?);
                }
                return Ok(Vec::new());
            }

            self.submit(&jobs)?;
            let last = *passes.last().unwrap();
            let mut values = live(buffer(last.dst), last);
            if config.remaining == 0 {
                return collect_host(values);
            }
            let mut results = host_vector(batch.count)?;
            let residual = &point[point.len() - config.remaining..];
            for _ in 0..batch.count {
                let dense = collect_host(values.by_ref().take(1 << config.remaining))?;
                let mut table = Table::from_evaluations(dense).ok_or(Error::Shape)?;
                for &r in residual {
                    table.fold_in_place(r).ok_or(Error::Shape)?;
                }
                results.push(table.evaluations()[0]);
            }
            Ok(results)
        })();
        // No CPU views or command encoders survive the synchronous call.
        for buffer in scratch.into_iter().flatten() {
            self.recycle(buffer);
        }
        result
    }
}

fn parameters(pass: Pass, point: &[Quadratic128]) -> [u64; 4] {
    let [a, b] = coordinates(point[pass.level]);
    match pass.op {
        Op::Early => {
            let [c, d] = coordinates(point[1]);
            [a, b, c, d]
        }
        Op::Strided => [a, b, pass.stride as u64, 0],
        _ => [a, b, pass.count as u64 | (1 << 32), 1],
    }
}

// A strided pass retains every second live input. The table pitch stays
// fixed, so the doubled stride also lands on the start of the next table.
fn live(buffer: &Buffer, pass: Pass) -> impl ExactSizeIterator<Item = Quadratic128> + '_ {
    let stride = if pass.op == Op::Strided {
        2 * pass.stride
    } else {
        1
    };
    buffer
        .words()
        .chunks_exact(2)
        .step_by(stride)
        .take(pass.count)
        .map(Quadratic128::decode)
}
