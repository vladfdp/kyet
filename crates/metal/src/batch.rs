use crate::{Error, MetalContext, dispatch::Buffer};
use kyet_field::{Binary64, Field, Quadratic128};
use kyet_polynomial::MultilinearEvaluationPolynomial as Table;
use std::{marker::PhantomData, rc::Rc};

/// Owned, contiguous table-major storage. Only the creating context may use it.
///
/// Logical length is independent of buffer capacity. There is no writable alias
/// when an operation consumes a batch to reuse its slots.
pub struct MetalBatch<F> {
    pub(crate) buffer: Buffer,
    pub(crate) count: usize,
    pub(crate) len: usize,
    owner: Rc<()>,
    field: PhantomData<F>,
}

impl<F> MetalBatch<F> {
    /// Returns the table count and entries per table.
    pub fn shape(&self) -> (usize, usize) {
        (self.count, self.len)
    }
    /// Returns the allocation size in bytes.
    pub fn capacity_bytes(&self) -> usize {
        self.buffer.bytes()
    }
}

/// Field coordinates supported by the shared buffer reader.
pub trait Coordinate: Field {
    /// Number of low-first 64-bit words per element.
    const WORDS: usize;
    /// Reconstructs an element from exactly `WORDS` native coordinates.
    /// Panics if fewer than the required words are supplied.
    fn decode(words: &[u64]) -> Self;
}
impl Coordinate for Binary64 {
    const WORDS: usize = 1;
    fn decode(words: &[u64]) -> Self {
        Self::from_bits(words[0]).unwrap()
    }
}
impl Coordinate for Quadratic128 {
    const WORDS: usize = 2;
    fn decode(words: &[u64]) -> Self {
        Self::new(Binary64::decode(&words[..1]), Binary64::decode(&words[1..]))
    }
}

/// Reserves host storage for a shape-dependent result before filling it.
pub(crate) fn host_vector<T>(count: usize) -> Result<Vec<T>, Error> {
    let mut result = Vec::new();
    result
        .try_reserve_exact(count)
        .map_err(|_| Error::Allocation)?;
    Ok(result)
}

/// Collects a known number of decoded elements without infallible growth.
pub(crate) fn collect_host<T>(values: impl ExactSizeIterator<Item = T>) -> Result<Vec<T>, Error> {
    let mut result = host_vector(values.len())?;
    result.extend(values);
    Ok(result)
}

#[test]
fn rejects_unrepresentable_host_payload() {
    assert_eq!(host_vector::<u64>(usize::MAX), Err(Error::Allocation));
}

impl MetalContext {
    pub(crate) fn batch<F>(&self, buffer: Buffer, count: usize, len: usize) -> MetalBatch<F> {
        MetalBatch {
            owner: self.identity.clone(),
            count,
            len,
            buffer,
            field: PhantomData,
        }
    }
    pub(crate) fn validate<F>(&self, batch: &MetalBatch<F>) -> Result<(), Error> {
        if !Rc::ptr_eq(&self.identity, &batch.owner) {
            return Err(Error::Context);
        }
        Ok(())
    }

    /// Packs a nonempty slice of equally sized tables into one shared allocation.
    /// The caller retains all inputs. Reuses returned storage of the same size.
    pub fn pack(&mut self, tables: &[Table<Binary64>]) -> Result<MetalBatch<Binary64>, Error> {
        let len = tables.first().ok_or(Error::Shape)?.evaluations().len();
        if tables.iter().any(|t| t.evaluations().len() != len) {
            return Err(Error::Shape);
        }
        self.fill_batch(tables.len(), len, |index, dst| {
            for (slot, value) in dst.iter_mut().zip(tables[index].evaluations()) {
                *slot = value.to_bits();
            }
        })
    }

    /// Fills one shared allocation directly, visiting tables in order.
    ///
    /// The callback writes all coefficient words of the current table. The
    /// table count must be positive and the length a power of two.
    pub fn populate(
        &mut self,
        count: usize,
        len: usize,
        mut fill: impl FnMut(usize, &mut [u64]),
    ) -> Result<MetalBatch<Binary64>, Error> {
        // Public callbacks must never see a previous caller's data. The
        // typed pack path overwrites every word itself and skips this pass.
        self.fill_batch(count, len, |i, dst| {
            dst.fill(0);
            fill(i, dst);
        })
    }

    fn fill_batch(
        &mut self,
        count: usize,
        len: usize,
        mut fill: impl FnMut(usize, &mut [u64]),
    ) -> Result<MetalBatch<Binary64>, Error> {
        if count == 0 || !len.is_power_of_two() {
            return Err(Error::Shape);
        }
        let entries = count.checked_mul(len).ok_or(Error::Limit)?;
        if entries > u32::MAX as usize {
            return Err(Error::Limit);
        }
        let mut buffer = self.take(entries.checked_mul(8).ok_or(Error::Limit)?, false)?;
        for (i, dst) in buffer.words_mut().chunks_exact_mut(len).enumerate() {
            fill(i, dst);
        }
        Ok(self.batch(buffer, count, len))
    }

    /// Copies the completed batch into newly allocated Rust tables in input order.
    /// Returns [`Error::Allocation`] if a host table or the result list cannot be reserved.
    pub fn read<F: Coordinate>(&self, batch: &MetalBatch<F>) -> Result<Vec<Table<F>>, Error> {
        self.validate(batch)?;
        let mut result = host_vector(batch.count)?;
        let words = batch.buffer.words();
        for row in words.chunks_exact(batch.len * F::WORDS).take(batch.count) {
            let entries = collect_host(row.chunks_exact(F::WORDS).map(F::decode))?;
            result.push(Table::from_evaluations(entries).ok_or(Error::Shape)?);
        }
        Ok(result)
    }

    /// Returns an owned allocation to the context for reuse.
    pub fn release<F>(&mut self, batch: MetalBatch<F>) -> Result<(), Error> {
        self.validate(&batch)?;
        self.recycle(batch.buffer);
        Ok(())
    }

    /// Drops retained buffers without invalidating outstanding batches.
    pub fn clear(&mut self) {
        self.pool.clear();
        self.basis = None;
    }

    /// Returns the live bytes held in the reusable buffer pool and cached basis map.
    pub fn retained_bytes(&self) -> usize {
        self.pool.iter().map(Buffer::bytes).sum::<usize>()
            + self.basis.as_ref().map_or(0, |(_, _, b)| b.bytes())
    }

    pub(crate) fn take(&mut self, bytes: usize, private: bool) -> Result<Buffer, Error> {
        if let Some(i) = self
            .pool
            .iter()
            .position(|b| b.bytes() == bytes && b.private == private)
        {
            Ok(self.pool.swap_remove(i))
        } else {
            self.alloc(bytes, private)
        }
    }
    pub(crate) fn recycle(&mut self, buffer: Buffer) {
        // Bound cached allocations when callers change shape repeatedly.
        if self.pool.len() == 4 {
            self.pool.remove(0);
        }
        self.pool.push(buffer);
    }
}
