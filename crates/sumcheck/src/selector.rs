//! Collapse a linear combination of Boolean selectors while preserving their openings.

use alloc::{vec, vec::Vec};
use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::{
    MultilinearEvaluationPolynomial as Mle, MultilinearPoly, equality_hypercube,
};

use crate::Error;

/// A sum of one to eight Boolean multilinear extensions in public input order.
///
/// Use the sum as one input of a smaller prover circuit when the original
/// circuit only consumes these inputs through their sum. Linearity holds
/// over the whole challenge field, including off the Boolean cube. This
/// replacement is invalid for a product of the original columns.
///
/// The verifier still checks the original circuit on independent openings
/// for every original input. The stored row index is derived from witness
/// data and the lookup pattern is variable-time.
pub struct SelectorGroup {
    rows: Vec<u8>,
    count: usize,
    sum: Mle<F2>,
}

/// How to reconstruct the original openings at the final point.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectorWeights {
    /// Build all `N` equality weights in a contiguous table.
    Dense,
    /// Build two half-dimension tables and multiply one pair per row.
    Split,
    /// Generate weights by traversing the Boolean tree with linear scratch.
    Stream,
}

impl SelectorGroup {
    /// Packs the columns into row indices and constructs their sum.
    ///
    /// Allocates one byte per vertex for row indices and one for the sum.
    /// Bit `j` of a row index stores column `j`. The original columns can
    /// be released afterwards. Returns [`Error::InputCount`] outside 1..=8
    /// columns, or [`Error::Dimension`] for inconsistent dimensions.
    pub fn new(columns: &[&Mle<F2>]) -> Result<Self, Error> {
        if !(1..=8).contains(&columns.len()) {
            return Err(Error::InputCount);
        }
        let n = columns[0].num_vars();
        if columns.iter().any(|c| c.num_vars() != n) {
            return Err(Error::Dimension);
        }
        let mut rows = vec![0u8; 1usize << n];
        for (i, column) in columns.iter().enumerate() {
            for (row, &bit) in rows.iter_mut().zip(column.evaluations()) {
                *row |= u8::from(bool::from(bit)) << i;
            }
        }
        let parity = rows
            .iter()
            .map(|x| F2::from(x.count_ones() & 1 == 1))
            .collect();
        Ok(Self {
            rows,
            count: columns.len(),
            sum: Mle::from_evaluations(parity).expect("same length as validated input"),
        })
    }

    /// Borrows the multilinear sum, suitable for [`crate::Table::Bit`].
    pub fn sum(&self) -> &Mle<F2> {
        &self.sum
    }

    /// Returns every original column's extension value in input order.
    ///
    /// The sum of the returned values equals the opening of [`Self::sum`].
    /// Uses 256 extension scalars on the stack, the selected equality
    /// scratch, and a new vector of results. Returns [`Error::Dimension`]
    /// for the wrong point length or [`Error::ResourceLimit`] for
    /// unrepresentable weight table sizes. These values alone do not
    /// authenticate the prover's inputs.
    pub fn openings(&self, point: &[Q], method: SelectorWeights) -> Result<Vec<Q>, Error> {
        if point.len() != self.sum.num_vars() {
            return Err(Error::Dimension);
        }
        let mut buckets = [Q::ZERO; 256];
        match method {
            SelectorWeights::Dense => {
                let weights = equality_hypercube(point).ok_or(Error::ResourceLimit)?;
                for (&row, w) in self.rows.iter().zip(weights) {
                    buckets[usize::from(row)] += w;
                }
            }
            SelectorWeights::Split => {
                let (lo, hi) = point.split_at(point.len().div_ceil(2));
                let low = equality_hypercube(lo).ok_or(Error::ResourceLimit)?;
                let high = equality_hypercube(hi).ok_or(Error::ResourceLimit)?;
                for (chunk, h) in self.rows.chunks_exact(low.len()).zip(high) {
                    for (&row, &w) in chunk.iter().zip(&low) {
                        buckets[usize::from(row)] += h * w;
                    }
                }
            }
            SelectorWeights::Stream => {
                let mut rows = self.rows.iter();
                crate::eq::stream(point, |w| {
                    let &row = rows.next().expect("one row per weight");
                    buckets[usize::from(row)] += w;
                });
            }
        }
        // Each column receives exactly the equality weights of its set bits.
        let mut result = vec![Q::ZERO; self.count];
        for (index, &value) in buckets.iter().take(1 << self.count).enumerate() {
            let mut mask = index;
            while mask != 0 {
                result[mask.trailing_zeros() as usize] += value;
                mask &= mask - 1;
            }
        }
        Ok(result)
    }
}
