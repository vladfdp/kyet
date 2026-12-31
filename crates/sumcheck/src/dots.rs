//! Direct dot products for batches of unscaled Binary64 products.

use alloc::vec::Vec;
use kyet_field::{
    Binary64 as B, Binary64ProductSum as Sum, ExtensionField, Field, Quadratic128 as Q,
};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;

use super::{Batch, CombinedBatch};
use crate::{Error, RoundPolynomial, Table, direct::Dot, inputs};

/// A weighted batch of unscaled products of two input gates.
///
/// The verifier uses the same weighted circuit as [`Batch::combine`].
/// The prover scans pairs of columns directly and folds each input ID once.
#[derive(Debug)]
pub struct ProductBatch {
    statement: CombinedBatch,
    terms: Vec<([usize; 2], Q)>,
}

impl Batch<'_> {
    /// Compiles a weighted sum of direct two-input products.
    ///
    /// Fix all claims first and use independent verifier weights as for
    /// [`Self::combine`]. Accepts repeated inputs, squares, duplicate claims,
    /// swapped operands and arbitrary sharing. Returns [`Error::InvalidGate`]
    /// if any selected output is not a product of two input gates, even at
    /// zero weight. Other errors and circuit limits match [`Self::combine`].
    /// Allocates the weighted circuit and one pair of input IDs and weight
    /// per claim. Merges equal unordered pairs in place in O(m log m)
    /// time for m claims. Only the prover skips pairs of total weight zero.
    /// The public circuit, weighted claim and opening order are unchanged.
    pub fn combine_products(&self, weights: &[Q]) -> Result<ProductBatch, Error> {
        if self.claims.len() != weights.len() {
            return Err(Error::InputCount);
        }
        let mut terms = self
            .claims
            .iter()
            .zip(weights)
            .map(|(&(id, _), &weight)| {
                let mut ids = self.factors(id).ok_or(Error::InvalidGate)?;
                ids.sort_unstable();
                Ok((ids, weight))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let statement = self.combine(weights)?;
        terms.sort_unstable_by_key(|&(ids, _)| ids);
        terms.dedup_by(|next, kept| {
            if next.0 != kept.0 {
                return false;
            }
            kept.1 += next.1;
            true
        });
        terms.retain(|&(_, weight)| !weight.is_zero());
        Ok(ProductBatch { statement, terms })
    }
}

impl ProductBatch {
    /// Borrows the public weighted sum, circuit and terminal checking API.
    pub fn statement(&self) -> &CombinedBatch {
        &self.statement
    }

    /// Starts a prover over ordered Binary64 inputs, without allocation.
    ///
    /// Checks dimensions and first-fold capacity as in [`CombinedBatch::prover`].
    /// Returns [`Error::InvalidInput`] for any column other than [`Table::Base`].
    /// The caller supplies correct sums to the original batch. The prover uses
    /// their weighted sum to reconstruct the first message's linear coefficient.
    pub fn prover<'a>(&'a self, tables: &'a [Table<'a>]) -> Result<ProductProver<'a>, Error> {
        let n = self.statement.num_vars;
        inputs::validate(self.statement.circuit(), n, tables)?;
        if tables.iter().any(|t| !matches!(t, Table::Base(_))) {
            return Err(Error::InvalidInput);
        }
        Ok(ProductProver {
            batch: self,
            tables: Columns::Base(tables),
            remaining: n,
            claim: self.statement.claim(),
            pending: None,
        })
    }
}

enum Columns<'a> {
    Base(&'a [Table<'a>]),
    Extension(Vec<Mle<Q>>),
}

/// A direct prover sharing the folded columns of a [`ProductBatch`].
///
/// Deliver each full polynomial to the ordinary weighted verifier before
/// sampling a challenge. Check the terminal obligation with independent or
/// authenticated openings for every input in the original order.
pub struct ProductProver<'a> {
    batch: &'a ProductBatch,
    tables: Columns<'a>,
    remaining: usize,
    claim: Q,
    pending: Option<[Q; 3]>,
}

impl ProductProver<'_> {
    /// Returns the full weighted quadratic in ascending coefficient order.
    ///
    /// Scans each remaining pair once with constant scratch, retaining three
    /// scalars and allocating at most three coefficients for delivery. Returns
    /// [`Error::PendingRound`] until the last message is bound and
    /// [`Error::Finished`] when no variables remain.
    pub fn round_polynomial(&mut self) -> Result<RoundPolynomial<Q>, Error> {
        if self.remaining == 0 {
            return Err(Error::Finished);
        }
        if self.pending.is_some() {
            return Err(Error::PendingRound);
        }
        let mut constant = Q::ZERO;
        let mut leading = Q::ZERO;
        match &self.tables {
            Columns::Base(tables) => {
                for &(ids, weight) in &self.batch.terms {
                    let pair = ids.map(|id| {
                        let Table::Base(t) = tables[id] else {
                            unreachable!("validated Binary64 input")
                        };
                        t
                    });
                    let (lo, hi) = if ids[0] == ids[1] {
                        crate::direct::square(pair[0], 1)
                    } else {
                        let (lo, hi) = coefficients::<B, Sum>(pair);
                        (lo.finish(), hi.finish())
                    };
                    constant += weight.mul_base(lo);
                    leading += weight.mul_base(hi);
                }
            }
            Columns::Extension(tables) => {
                for &(ids, weight) in &self.batch.terms {
                    let (lo, hi) = if ids[0] == ids[1] {
                        crate::direct::square(&tables[ids[0]], 1)
                    } else {
                        let (lo, hi) = coefficients::<Q, [Sum; 3]>(ids.map(|id| &tables[id]));
                        (lo.finish(), hi.finish())
                    };
                    constant += weight * lo;
                    leading += weight * hi;
                }
            }
        }
        // Only the combined root is constrained by the current endpoint sum.
        let coefficients = [constant, self.claim + leading, leading];
        self.pending = Some(coefficients);
        Ok(RoundPolynomial::from_coefficients(coefficients.to_vec()))
    }

    /// Binds the next variable and updates the weighted sum by Horner evaluation.
    ///
    /// First binding allocates a half-length extension table per input ID.
    /// Later bindings reuse those allocations. Returns [`Error::MissingRound`]
    /// or [`Error::Finished`] for an out-of-order challenge.
    pub fn bind(&mut self, r: Q) -> Result<(), Error> {
        if self.remaining == 0 {
            return Err(Error::Finished);
        }
        let [a, b, c] = self.pending.take().ok_or(Error::MissingRound)?;
        self.claim = a + r * (b + r * c);
        match &mut self.tables {
            Columns::Base(tables) => {
                self.tables = Columns::Extension(tables.iter().map(|t| t.first_fold(r)).collect());
            }
            Columns::Extension(tables) => {
                for t in tables {
                    t.fold_in_place(r).expect("a remaining variable");
                }
            }
        }
        self.remaining -= 1;
        Ok(())
    }

    /// Returns one evaluation per input ID, including any unused IDs.
    ///
    /// Allocates the result vector, embedding single entries directly for
    /// zero variables. Returns [`Error::Incomplete`] before all bindings.
    pub fn finish(self) -> Result<Vec<Q>, Error> {
        if self.remaining != 0 {
            return Err(Error::Incomplete);
        }
        Ok(match self.tables {
            Columns::Base(tables) => tables.iter().map(|t| t.value(0)).collect(),
            Columns::Extension(tables) => tables.iter().map(|t| t.evaluations()[0]).collect(),
        })
    }
}

// Two suffixes per iteration, with one scalar pair for the final round.
// Delay reduction of both dot products until this whole term has been read.
fn coefficients<F: Field, D: Dot<F, F>>([a, b]: [&Mle<F>; 2]) -> (D, D) {
    let (a, a_tail) = a.evaluations().as_chunks::<4>();
    let (b, b_tail) = b.evaluations().as_chunks::<4>();
    let mut lo = D::EMPTY;
    let mut hi = D::EMPTY;
    for (&[a0, a1, a2, a3], &[b0, b1, b2, b3]) in a.iter().zip(b) {
        lo.add([a0, a2], [b0, b2]);
        hi.add([a0 + a1, a2 + a3], [b0 + b1, b2 + b3]);
    }
    if let (&[a0, a1], &[b0, b1]) = (a_tail, b_tail) {
        lo.add([a0], [b0]);
        hi.add([a0 + a1], [b0 + b1]);
    }
    (lo, hi)
}
