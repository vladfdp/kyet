use core::alloc::Layout;

use kyet_field::{Binary64, ExtensionField, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};

use crate::{Circuit, Error, cube_size};

/// A borrowed input column in Boolean vertex order, with variable zero varying fastest.
///
/// Bits embed as zero and one. A base element `a` embeds as `(a, 0)`.
/// Columns can have different fields but must have the same variable count.
#[derive(Clone, Copy, Debug)]
pub enum Table<'a> {
    /// A Boolean column.
    Bit(&'a Mle<F2>),
    /// A polynomial-basis column over the degree-64 field.
    Base(&'a Mle<Binary64>),
    /// A column already in the challenge field.
    Extension(&'a Mle<Q>),
}

impl Table<'_> {
    /// Returns the number of variables, zero for a one-entry table.
    pub fn num_vars(&self) -> usize {
        match self {
            Self::Bit(t) => t.num_vars(),
            Self::Base(t) => t.num_vars(),
            Self::Extension(t) => t.num_vars(),
        }
    }

    /// Returns one vertex value embedded in the challenge field without allocation.
    ///
    /// Panics if `index` is outside the table.
    #[inline]
    pub fn value(&self, index: usize) -> Q {
        match self {
            Self::Bit(t) => {
                if bool::from(t.evaluations()[index]) {
                    Q::ONE
                } else {
                    Q::ZERO
                }
            }
            Self::Base(t) => Q::embed(t.evaluations()[index]),
            Self::Extension(t) => t.evaluations()[index],
        }
    }

    /// Allocates the half-length working table for the first binding.
    pub(crate) fn first_fold(&self, r: Q) -> Mle<Q> {
        match self {
            Self::Bit(t) => {
                let (pairs, _) = t.evaluations().as_chunks::<2>();
                let values = pairs.iter().map(|&[a, b]| fold_bit(a, b, r)).collect();
                Mle::from_evaluations(values)
            }
            Self::Base(t) => t.fold_ext(r),
            Self::Extension(t) => t.fold(r),
        }
        .expect("binding a validated, nonconstant column")
    }
}

#[inline]
pub(crate) fn fold_bit(a: F2, b: F2, r: Q) -> Q {
    match (bool::from(a), bool::from(b)) {
        (false, false) => Q::ZERO,
        (false, true) => r,
        (true, false) => Q::ONE + r,
        (true, true) => Q::ONE,
    }
}

/// Checks the public dimensions for consumers that scan without folding.
pub(crate) fn validate_shape(
    circuit: &Circuit<Q>,
    num_vars: usize,
    tables: &[Table<'_>],
) -> Result<usize, Error> {
    let len = cube_size(num_vars)?;
    if tables.len() != circuit.input_count() {
        return Err(Error::InputCount);
    }
    if tables.iter().any(|t| t.num_vars() != num_vars) {
        return Err(Error::Dimension);
    }
    Ok(len)
}

/// Checks the combined first-fold payload before allocating dense columns.
pub(crate) fn validate(
    circuit: &Circuit<Q>,
    num_vars: usize,
    tables: &[Table<'_>],
) -> Result<(), Error> {
    let len = validate_shape(circuit, num_vars, tables)?;
    fold_bytes(len, tables.len()).map(|_| ())
}

fn fold_bytes(len: usize, count: usize) -> Result<usize, Error> {
    let entries = (len / 2).checked_mul(count).ok_or(Error::ResourceLimit)?;
    Layout::array::<Q>(entries)
        .map(|layout| layout.size())
        .map_err(|_| Error::ResourceLimit)
}

impl Circuit<Q> {
    /// Returns the first fold's dense extension-table payload in bytes.
    ///
    /// The ordinary prover retains one half-length column per input ID,
    /// including unused IDs and aliases. The result is zero for zero
    /// variables or no inputs. Original inputs, spare capacity, metadata,
    /// messages and scratch are additional. Use this estimate before
    /// construction to compare the payload with an application budget.
    ///
    /// Returns an error if the cube or combined payload cannot be represented.
    /// This performs no allocation and cannot guarantee allocation success.
    pub fn first_fold_bytes(&self, num_vars: usize) -> Result<usize, Error> {
        fold_bytes(cube_size(num_vars)?, self.input_count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn both_embedding_paths_and_all_boolean_pairs_agree() {
        let bits = Mle::from_evaluations(
            [false, false, false, true, true, false, true, true]
                .map(F2::from)
                .to_vec(),
        )
        .unwrap();
        let base = Mle::from_evaluations(
            bits.evaluations()
                .iter()
                .map(|&b| {
                    if bool::from(b) {
                        Binary64::ONE
                    } else {
                        Binary64::ZERO
                    }
                })
                .collect(),
        )
        .unwrap();
        let extension =
            Mle::from_evaluations(base.evaluations().iter().copied().map(Q::embed).collect())
                .unwrap();
        for r in [Q::ZERO, Q::ONE, Q::new(Binary64::ONE, Binary64::ONE)] {
            for table in [
                Table::Bit(&bits),
                Table::Base(&base),
                Table::Extension(&extension),
            ] {
                assert_eq!(table.num_vars(), 3);
                for i in 0..8 {
                    assert_eq!(table.value(i), extension.evaluations()[i]);
                }
                assert_eq!(
                    table.first_fold(r).evaluations(),
                    &[Q::ZERO, r, Q::ONE + r, Q::ONE]
                );
            }
        }
    }

    #[test]
    fn high_bit_fold_matches_reduction_vector() {
        let b = |v| Binary64::from_bits(v).unwrap();
        let high = b(1 << 63);
        let base = Mle::from_evaluations(vec![b(0), high, b(1), b(3)]).unwrap();
        let folded = Table::Base(&base).first_fold(Q::new(b(2), high));
        assert_eq!(
            folded.evaluations(),
            &[
                Q::new(b(0x1b), b(0xc00000000000005a)),
                Q::new(b(5), b(0x1b))
            ]
        );
    }
}
