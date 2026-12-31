//! Equality-weighted openings of packed Boolean columns.

use alloc::{vec, vec::Vec};
use kyet_field::{F2, Field, Quadratic128 as Q};
use kyet_polynomial::{
    MultilinearEvaluationPolynomial as Mle, MultilinearPoly, equality_hypercube,
};

use crate::{Error, PackedBits};

/// The sum of one to eight packed Boolean input columns.
///
/// Use the sum as a single prover input only where the original circuit
/// consumes those columns through their sum. Use independent openings of
/// all original inputs to check the original circuit. The packed columns
/// stay borrowed until this group is dropped. Table lookups depend on their
/// contents and are variable-time.
pub struct PackedSelectors<'a> {
    columns: Vec<&'a PackedBits>,
    sum: Mle<F2>,
}

impl<'a> PackedSelectors<'a> {
    /// Computes the Boolean sum by XORing packed bytes before expansion.
    ///
    /// Allocates one dense Boolean table of `2^n` entries and copies the
    /// column references. Repeated inputs contribute once per occurrence.
    /// Returns [`Error::InputCount`] outside 1..=8 columns, [`Error::Dimension`]
    /// for unequal dimensions, or [`Error::ResourceLimit`] if the sum table
    /// cannot be reserved.
    pub fn new(columns: &[&'a PackedBits]) -> Result<Self, Error> {
        if !(1..=8).contains(&columns.len()) {
            return Err(Error::InputCount);
        }
        let first = columns[0];
        let n = first.num_vars();
        if columns.iter().any(|c| c.num_vars() != n) {
            return Err(Error::Dimension);
        }
        let len = 1usize << n;
        let mut sum = Vec::new();
        sum.try_reserve_exact(len)
            .map_err(|_| Error::ResourceLimit)?;
        for i in 0..first.bytes().len() {
            let byte = columns
                .iter()
                .fold(0, |acc, column| acc ^ column.bytes()[i]);
            for bit in 0..len.min(8) {
                sum.push(F2::from((byte >> bit) & 1 != 0));
            }
        }
        Ok(Self {
            columns: columns.to_vec(),
            sum: Mle::from_evaluations(sum).expect("one value per Boolean vertex"),
        })
    }

    /// Borrows the sum in the dense layout required by [`crate::Table::Bit`].
    pub fn sum(&self) -> &Mle<F2> {
        &self.sum
    }

    /// Evaluates each original column at the supplied point in input order.
    ///
    /// Uses up to 256 subset sums on small columns, or 256 buckets per
    /// column and eight low-coordinate weights for larger inputs. For the
    /// `h = max(n - 3, 0)` higher coordinates, two equality tables use
    /// `2^ceil(h/2) + 2^floor(h/2)` scalars. The returned vector holds one
    /// scalar per input. Returns [`Error::Dimension`] for a wrong point
    /// length or [`Error::ResourceLimit`] if the weights cannot be reserved.
    pub fn openings(&self, point: &[Q]) -> Result<Vec<Q>, Error> {
        if point.len() != self.sum.num_vars() {
            return Err(Error::Dimension);
        }
        let (low, high) = point.split_at(point.len().min(3));
        let small = self.columns[0].bytes().len() < 256;
        let weights = if small {
            subset_weights(low)?
        } else {
            equality_hypercube(low).ok_or(Error::ResourceLimit)?
        };
        let (left, right) = high.split_at(high.len().div_ceil(2));
        let left = equality_hypercube(left).ok_or(Error::ResourceLimit)?;
        let right = equality_hypercube(right).ok_or(Error::ResourceLimit)?;
        let mut result = vec![Q::ZERO; self.columns.len()];
        // Below 256 bytes per column direct evaluation avoids scanning
        // a larger array of mostly unused buckets.
        let mut buckets = if small {
            Vec::new()
        } else {
            vec![[[Q::ZERO; 1]; 256]; self.columns.len()]
        };
        for (i, &upper) in right.iter().enumerate() {
            for (j, &lower) in left.iter().enumerate() {
                let byte = i * left.len() + j;
                let weight = upper * lower;
                if small {
                    for (dst, column) in result.iter_mut().zip(&self.columns) {
                        *dst += weight * weights[usize::from(column.bytes()[byte])];
                    }
                } else {
                    for (table, column) in buckets.iter_mut().zip(&self.columns) {
                        table[usize::from(column.bytes()[byte])][0] += weight;
                    }
                }
            }
        }
        for (dst, table) in result.iter_mut().zip(&mut buckets) {
            *dst = weighted_buckets(table, &weights)[0];
        }
        Ok(result)
    }
}

// For each possible byte, sum the equality weights of its set bits.
// At n < 3 the padding invariant leaves only 2, 4 or 16 possible bytes.
pub(crate) fn subset_weights(point: &[Q]) -> Result<Vec<Q>, Error> {
    let weights = equality_hypercube(point).ok_or(Error::ResourceLimit)?;
    let mut subset = vec![Q::ZERO; 1 << weights.len()];
    for mask in 1..subset.len() {
        let bit = mask.trailing_zeros() as usize;
        subset[mask] = subset[mask & (mask - 1)] + weights[bit];
    }
    Ok(subset)
}

// A mask's weight is the sum of the weights of its set bits. At bit j
// the upper half gives its marginal. Fold that half into the lower half
// so later bits see both choices of j. Costs one product per bit and lane.
pub(crate) fn weighted_buckets<const LANES: usize>(
    buckets: &mut [[Q; LANES]],
    weights: &[Q],
) -> [Q; LANES] {
    debug_assert_eq!(buckets.len(), 1 << weights.len());
    let mut result = [Q::ZERO; LANES];
    for (bit, &weight) in weights.iter().enumerate().rev() {
        let (low, high) = buckets.split_at_mut(1 << bit);
        let mut selected = [Q::ZERO; LANES];
        for (dst, src) in low.iter_mut().zip(high.iter()) {
            for j in 0..LANES {
                selected[j] += src[j];
                dst[j] += src[j];
            }
        }
        for j in 0..LANES {
            result[j] += selected[j] * weight;
        }
    }
    result
}
