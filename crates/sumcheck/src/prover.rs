use alloc::{vec, vec::Vec};

use kyet_field::{Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};

use crate::{
    Circuit, Error, RoundPolynomial, Table, inputs,
    kernels::{Accumulator, Options},
};

/// An interactive sumcheck prover over borrowed input tables.
///
/// Call [`Self::round_polynomial`] once before each [`Self::bind`].
/// The first challenge always produces owned, half-length extension-field
/// tables, even for zero and one. Later bindings reuse those allocations.
/// Each input ID folds once per round regardless of its number of uses.
pub struct Prover<'a> {
    circuit: &'a Circuit<Q>,
    tables: Tables<'a>,
    remaining: usize,
    options: Options,
    claim: Option<Q>,
    pending: Pending,
}

enum Pending {
    Ready,
    Sent,
    Track(RoundPolynomial<Q>),
}

enum Tables<'a> {
    Initial(&'a [Table<'a>]),
    Uniform(Vec<Mle<Q>>),
}

impl Tables<'_> {
    /// Supplies all columns of one suffix at a time, in input ID order.
    fn scan(&self, entries: usize, mut push: impl FnMut(&[(Q, Q)])) {
        fn visit<T>(
            columns: &[T],
            entries: usize,
            mut pair: impl FnMut(&T, usize) -> (Q, Q),
            push: &mut impl FnMut(&[(Q, Q)]),
        ) {
            // With no inputs a constant repeats an even number of times
            // until the last round, cancelling in characteristic two.
            if columns.is_empty() && entries > 2 {
                return;
            }
            let mut pairs = vec![(Q::ZERO, Q::ZERO); columns.len()];
            for i in (0..entries).step_by(2) {
                for (slot, column) in pairs.iter_mut().zip(columns) {
                    *slot = pair(column, i);
                }
                push(&pairs);
            }
        }

        match self {
            Self::Initial(tables) => visit(
                tables,
                entries,
                |t, i| (t.value(i), t.value(i + 1)),
                &mut push,
            ),
            Self::Uniform(tables) => visit(
                tables,
                entries,
                |t, i| {
                    let v = t.evaluations();
                    (v[i], v[i + 1])
                },
                &mut push,
            ),
        }
    }
}

impl<'a> Prover<'a> {
    /// Borrows a circuit and its columns without allocating.
    ///
    /// Rejects inconsistent input counts or dimensions and unrepresentable
    /// working sizes. The explicit variable count also covers input-free circuits.
    pub fn new(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
    ) -> Result<Self, Error> {
        Self::with_options(circuit, num_vars, tables, Options::default(), None)
    }

    /// Starts with explicit CPU options and an optional known initial sum.
    ///
    /// Checks the same dimensions as [`Self::new`]. A supplied sum must
    /// be correct. It is not independently checked here. Without it the
    /// first round computes all coefficients. Claim-aware options retain
    /// a copy of the pending polynomial to evaluate at the next challenge.
    /// No option performs an extra scan to obtain a missing sum.
    pub fn with_options(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
        options: Options,
        claim: Option<Q>,
    ) -> Result<Self, Error> {
        inputs::validate(circuit, num_vars, tables)?;
        Ok(Self {
            circuit,
            tables: Tables::Initial(tables),
            remaining: num_vars,
            options,
            claim,
            pending: Pending::Ready,
        })
    }

    /// Returns the full round polynomial in ascending coefficient order.
    ///
    /// Allocates gate scratch, a pair per input and an accumulator for the
    /// output coefficients. The suffix loop allocates nothing. Returns an
    /// error if a message awaits binding or all variables have been bound.
    pub fn round_polynomial(&mut self) -> Result<RoundPolynomial<Q>, Error> {
        if self.remaining == 0 {
            return Err(Error::Finished);
        }
        if !matches!(self.pending, Pending::Ready) {
            return Err(Error::PendingRound);
        }
        let entries = 1 << self.remaining;
        let message = match &self.tables {
            Tables::Initial(columns) if self.options.native => {
                crate::kernels::mixed::compute(self.circuit, columns, entries)
            }
            tables => {
                let mut round = Accumulator::new(self.circuit, self.options, self.claim);
                tables.scan(entries, |pairs| round.push(pairs));
                round.finish()
            }
        };
        self.pending = if self.options.needs_claim() && self.remaining > 1 {
            Pending::Track(message.clone())
        } else {
            Pending::Sent
        };
        Ok(message)
    }

    /// Binds the next low coordinate after sending the corresponding message.
    ///
    /// Returns an error before a message or after the final challenge. For
    /// length `N` inputs the first call allocates `N/2` extension elements
    /// per column. Later calls fold in place and retain those capacities.
    pub fn bind(&mut self, r: Q) -> Result<(), Error> {
        if self.remaining == 0 {
            return Err(Error::Finished);
        }
        self.claim = match core::mem::replace(&mut self.pending, Pending::Ready) {
            Pending::Ready => return Err(Error::MissingRound),
            Pending::Sent => None,
            Pending::Track(g) => Some(g.evaluate(r)),
        };
        match &mut self.tables {
            Tables::Initial(tables) => {
                self.tables = Tables::Uniform(tables.iter().map(|t| t.first_fold(r)).collect());
            }
            Tables::Uniform(tables) => {
                for t in tables {
                    t.fold_in_place(r)
                        .expect("a remaining variable implies at least two entries");
                }
            }
        }
        self.remaining -= 1;
        Ok(())
    }

    /// Returns the input evaluations in input ID order after all bindings.
    ///
    /// Allocates one result per input. For zero variables, embeds the sole
    /// entries directly. Returns an error if any challenge is outstanding.
    /// A verifier needs independent or authenticated values at this point.
    pub fn finish(self) -> Result<Vec<Q>, Error> {
        if self.remaining != 0 {
            return Err(Error::Incomplete);
        }
        Ok(match self.tables {
            Tables::Initial(tables) => tables.iter().map(|t| t.value(0)).collect(),
            Tables::Uniform(tables) => tables.iter().map(|t| t.evaluations()[0]).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Gate;
    use kyet_field::{Binary64, F2};

    #[test]
    fn one_switch_and_stable_working_buffers_even_for_boolean_challenges() {
        let bits = Mle::from_evaluations(vec![F2::ZERO, F2::ONE, F2::ONE, F2::ZERO]).unwrap();
        let base = Mle::from_evaluations(vec![Binary64::ONE; 4]).unwrap();
        let y = Q::new(Binary64::ZERO, Binary64::ONE);
        let extension = Mle::from_evaluations(vec![y; 4]).unwrap();
        let columns = [
            Table::Bit(&bits),
            Table::Base(&base),
            Table::Extension(&extension),
        ];
        let circuit = Circuit::from_products(3, &[(Q::ONE, &[0, 0, 1, 2])]).unwrap();
        for r in [Q::ZERO, Q::ONE, y] {
            let mut prover = Prover::new(&circuit, 2, &columns).unwrap();
            assert_eq!(prover.bind(r), Err(Error::MissingRound));
            prover.round_polynomial().unwrap();
            assert!(matches!(prover.tables, Tables::Initial(_)));
            assert_eq!(prover.round_polynomial(), Err(Error::PendingRound));
            prover.bind(r).unwrap();
            let Tables::Uniform(working) = &prover.tables else {
                panic!()
            };
            assert_eq!(working.len(), 3);
            assert_eq!(working[0].evaluations(), &[r, Q::ONE + r]);
            let buffers: Vec<_> = working.iter().map(|t| t.evaluations().as_ptr()).collect();
            assert_eq!(prover.bind(y), Err(Error::MissingRound));
            prover.round_polynomial().unwrap();
            prover.bind(y).unwrap();
            let Tables::Uniform(working) = &prover.tables else {
                panic!()
            };
            for (column, ptr) in working.iter().zip(buffers) {
                assert_eq!(column.evaluations().as_ptr(), ptr);
                assert_eq!(column.evaluations().len(), 1);
            }
            assert_eq!(prover.bind(y), Err(Error::Finished));
            assert_eq!(prover.round_polynomial(), Err(Error::Finished));
            assert_eq!(prover.finish().unwrap(), [r + y, Q::ONE, y]);
        }
    }

    #[test]
    fn input_free_constants_follow_the_declared_dimension() {
        let circuit = Circuit::new(0, vec![Gate::Constant(Q::ONE)], 0).unwrap();
        let mut prover = Prover::new(&circuit, 2, &[]).unwrap();
        assert!(prover.round_polynomial().unwrap().coefficients().is_empty());
        prover.bind(Q::ZERO).unwrap();
        assert_eq!(prover.round_polynomial().unwrap().coefficients(), &[Q::ONE]);
        prover.bind(Q::ONE).unwrap();
        assert!(prover.finish().unwrap().is_empty());
    }
}
