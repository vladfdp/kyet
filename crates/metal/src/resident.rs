//! Resident Boolean input for repeated packed evaluations.

use crate::{
    Error, Factor, MetalContext,
    batch::host_vector,
    dispatch::{Buffer, Job},
};
use kyet_field::Quadratic128;
use std::rc::Rc;

const LOW_BITS: usize = 10;
const WORDS_PER_ROW: usize = 32;
const LANES: usize = 32;
const ROWS_PER_GROUP: usize = LANES / 2;
const KERNEL: &str = "bitdot_2";

/// A shared copy of complete Boolean tables in low-bit-first word order.
///
/// Only the creating context may evaluate or recycle this allocation.
/// Dropping the handle frees its buffer. Use [`MetalContext::release_bits`]
/// to make the storage available for reuse instead.
pub struct PackedTables {
    buffer: Buffer,
    owner: Rc<()>,
    variables: usize,
    count: usize,
}

impl PackedTables {
    /// Returns the table count and number of Boolean entries per table.
    pub fn shape(&self) -> (usize, usize) {
        (self.count, 1usize << self.variables)
    }

    /// Returns the shared allocation size in bytes.
    pub fn capacity_bytes(&self) -> usize {
        self.buffer.bytes()
    }

    fn validate_owner(&self, gpu: &MetalContext) -> Result<(), Error> {
        if Rc::ptr_eq(&self.owner, &gpu.identity) {
            Ok(())
        } else {
            Err(Error::Context)
        }
    }
}

// Reuse the same row count and launch dimensions for every point.
struct Grid {
    shape: [u64; 1],
    threads: usize,
    partial_bytes: usize,
}

impl Grid {
    fn job<'a>(&'a self, batch: &'a PackedTables, factor: &'a Factor, dots: &'a Buffer) -> Job<'a> {
        Job {
            name: KERNEL,
            buffers: [Some(&batch.buffer), Some(dots), Some(&factor.low)],
            params: &self.shape,
            threads: self.threads,
            group: LANES,
        }
    }
}

impl MetalContext {
    /// Copies complete Boolean tables into one reusable shared allocation.
    ///
    /// Tables are consecutive and have 10 to 26 variables. Entry `i` of
    /// each table occupies bit `i % 32` of its word `i / 32`. The caller
    /// retains the input slice. The copy occupies exactly four bytes per
    /// word and can reuse an allocation returned to the context.
    ///
    /// Empty or incomplete input and invalid dimensions return [`Error::Shape`].
    /// More than `u32::MAX` words or an unsupported allocation size returns
    /// [`Error::Limit`]. Allocation failure returns [`Error::Allocation`].
    pub fn pack_bits(&mut self, words: &[u32], variables: usize) -> Result<PackedTables, Error> {
        if !(LOW_BITS..=26).contains(&variables) {
            return Err(Error::Shape);
        }
        let table_words = 1usize << (variables - 5);
        if words.is_empty() || !words.len().is_multiple_of(table_words) {
            return Err(Error::Shape);
        }
        Ok(PackedTables {
            buffer: self.copy_bit_rows(words)?,
            owner: self.identity.clone(),
            variables,
            count: words.len() / table_words,
        })
    }

    /// Copies whole 1,024-bit rows into a shared buffer, low word first.
    pub(crate) fn copy_bit_rows(&mut self, words: &[u32]) -> Result<Buffer, Error> {
        if words.is_empty() || !words.len().is_multiple_of(WORDS_PER_ROW) {
            return Err(Error::Shape);
        }
        u32::try_from(words.len()).map_err(|_| Error::Limit)?;
        let mut input = self.take(std::mem::size_of_val(words), false)?;
        for (dst, &[lo, hi]) in input.words_mut().iter_mut().zip(words.as_chunks::<2>().0) {
            *dst = u64::from(lo) | (u64::from(hi) << 32);
        }
        Ok(input)
    }

    /// Consumes the batch and returns its storage to the context pool.
    ///
    /// A foreign batch is dropped and returns [`Error::Context`].
    pub fn release_bits(&mut self, batch: PackedTables) -> Result<(), Error> {
        batch.validate_owner(self)?;
        self.recycle(batch.buffer);
        Ok(())
    }

    // Reject every incompatible point before reserving scratch or submitting.
    fn bit_grid(&mut self, batch: &PackedTables, factors: &[Factor]) -> Result<Grid, Error> {
        batch.validate_owner(self)?;
        if factors.is_empty() {
            return Err(Error::Shape);
        }
        let high = 1usize << (batch.variables - LOW_BITS);
        for factor in factors {
            factor.validate_owner(self)?;
            if factor.columns != 1 << LOW_BITS || factor.high.len() != high {
                return Err(Error::Shape);
            }
        }
        let (width, limit) = self.geometry(KERNEL)?;
        if width != LANES || width > limit {
            return Err(Error::Limit);
        }
        // pack_bits bounds 32 * rows by u32::MAX. Padded lane pairs read
        // the last complete row and suppress stores beyond the row count.
        let rows = batch.count.checked_mul(high).ok_or(Error::Limit)?;
        let shape = [u64::from(u32::try_from(rows).map_err(|_| Error::Limit)?)];
        let threads = rows
            .div_ceil(ROWS_PER_GROUP)
            .checked_mul(LANES)
            .ok_or(Error::Limit)?;
        let partial_bytes = rows.checked_mul(16).ok_or(Error::Limit)?;
        Ok(Grid {
            shape,
            threads,
            partial_bytes,
        })
    }

    /// Returns one evaluation per resident table at a prepared point.
    ///
    /// Prepare a factor with [`Self::prepare_factor`] at split ten and the
    /// same variable count as the batch. All sizes use two lanes per row,
    /// with addresses independent of the Boolean values. The CPU waits once
    /// and applies the high weights. The batch and weights remain reusable.
    ///
    /// Shared scratch occupies 16 bytes per 128 bytes of input and returns
    /// to the pool. The result holds 16 bytes per table. Foreign handles
    /// return [`Error::Context`] and invalid splits or dimensions return
    /// [`Error::Shape`]. Device limits, allocation and command errors propagate.
    pub fn evaluate_bits_resident(
        &mut self,
        batch: &PackedTables,
        factor: &Factor,
    ) -> Result<Vec<Quadratic128>, Error> {
        let grid = self.bit_grid(batch, std::slice::from_ref(factor))?;
        let dots = self.take(grid.partial_bytes, false)?;
        let result = self
            .submit(&[grid.job(batch, factor, &dots)])
            .and_then(|()| factor.finish_rows(&dots));
        self.recycle(dots);
        result
    }

    /// Returns evaluations in point order, then table order, with one wait.
    ///
    /// Each factor must satisfy [`Self::evaluate_bits_resident`]. An empty
    /// factor list returns [`Error::Shape`]. Every handle is checked before
    /// dispatch. One command contains a separate job for each point and
    /// leaves the input batch and factors unchanged.
    ///
    /// For `m` points, `B` tables and `P` resident input bytes, simultaneous
    /// shared scratch is `m * P / 8` bytes. The returned vectors contain
    /// `16 * m * B` bytes of scalars. Host descriptors use `O(m)` space.
    /// The bounded context pool can retain up to four buffers after the call.
    pub fn evaluate_bits_many(
        &mut self,
        batch: &PackedTables,
        factors: &[Factor],
    ) -> Result<Vec<Vec<Quadratic128>>, Error> {
        let grid = self.bit_grid(batch, factors)?;
        let mut dots = host_vector(factors.len())?;
        let result = (|| {
            let mut answers = host_vector(factors.len())?;
            let mut jobs = host_vector(factors.len())?;
            for _ in factors {
                dots.push(self.take(grid.partial_bytes, false)?);
            }
            for (factor, partial) in factors.iter().zip(&dots) {
                jobs.push(grid.job(batch, factor, partial));
            }
            self.submit(&jobs)?;
            drop(jobs);
            for (factor, partial) in factors.iter().zip(&dots) {
                answers.push(factor.finish_rows(partial)?);
            }
            Ok(answers)
        })();
        for partial in dots {
            self.recycle(partial);
        }
        result
    }
}
