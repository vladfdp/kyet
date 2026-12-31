//! Persistent workers over contiguous ranges of high Boolean coordinates.

use alloc::{boxed::Box, sync::Arc, vec::Vec};
use core::ops::Range;
use kyet_field::{ExtensionField, Field};
use std::{
    sync::mpsc::{self, Receiver, Sender},
    thread::{self, JoinHandle},
};

use super::{
    Circuit, Error, Mle, Options, Pending, Prover, Q, RoundPolynomial, Strategy, Table, Tables,
    parallel::{Workers, for_each},
};
use crate::{Direct, inputs::fold_bit};

/// An interactive prover that keeps workers across multiple rounds.
///
/// Construct with [`Prover::prepare_pooled`]. Each worker owns a contiguous
/// range of the original high coordinates. The caller adds their round
/// polynomials and sends every worker the same challenge. A serial tail
/// reassembles the columns in their original order. Dropping this prover
/// closes the channels and joins the workers, even mid-proof.
pub struct PooledProver<'a> {
    local: Prover<'a>,
    workers: Vec<Worker<'a>>,
    shards: usize,
    min_pairs: usize,
}

impl<'a> Prover<'a> {
    /// Computes the sum and prepares a proof with persistent CPU workers.
    ///
    /// Available with the `parallel` feature. Uses the same table checks,
    /// kernel selection and thread limits as [`Self::prepare_direct_parallel`].
    /// The first message uses ordinary scoped workers. The first challenge
    /// splits the folded columns among a power of two workers, including the
    /// caller, limited by `count` and `min_pairs` per range in round two.
    /// Each worker owns its columns until its next scan would be smaller
    /// than `min_pairs`. Then one serial prover finishes the proof.
    ///
    /// The first fold has the same total element count as [`Self::prepare`].
    /// Budget a shared circuit copy, scratch per active range and at most
    /// `count - 1` additional stacks. Joining the ranges temporarily adds
    /// a second copy of the remaining entries. A failed worker start falls
    /// back to running that range on the caller. This creates no global pool.
    pub fn prepare_pooled(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
        mode: Direct,
        count: usize,
        min_pairs: usize,
    ) -> Result<(Q, PooledProver<'a>), Error> {
        let (sum, local) =
            Self::prepare_direct_parallel(circuit, num_vars, tables, mode, count, min_pairs)?;
        let shards = if num_vars < 2 || tables.is_empty() {
            1
        } else {
            let limit = count.min((1usize << (num_vars - 2)) / min_pairs);
            1usize << limit.max(1).ilog2()
        };
        Ok((
            sum,
            PooledProver {
                local,
                workers: Vec::new(),
                shards,
                min_pairs,
            },
        ))
    }
}

impl<'a> PooledProver<'a> {
    /// Returns the next full polynomial, with [`Prover::round_polynomial`] errors.
    ///
    /// Adds the local coefficient vectors, padding high zeros as necessary.
    /// A queued message can coexist with its tracked copy. The caller
    /// also allocates the combined polynomial.
    pub fn round_polynomial(&mut self) -> Result<RoundPolynomial<Q>, Error> {
        let first = self.local.round_polynomial()?;
        if self.workers.is_empty() {
            return Ok(first);
        }
        // The caller's high coefficients may cancel even when another
        // range reaches the bound. Reserve the full width once.
        let mut sum = Vec::with_capacity(self.local.circuit.degree_bound() + 1);
        sum.extend_from_slice(first.coefficients());
        drop(first);
        for worker in &mut self.workers {
            let message = worker.message();
            let part = message.coefficients();
            if part.len() > sum.len() {
                sum.resize(part.len(), Q::ZERO);
            }
            for (dst, &x) in sum.iter_mut().zip(part) {
                *dst += x;
            }
        }
        Ok(RoundPolynomial::from_coefficients(sum))
    }

    /// Binds the next low coordinate with the same ordering and errors as [`Prover::bind`].
    ///
    /// Allocates the folded columns at the first bind. When the ranges join,
    /// their still-live entries are copied once into the serial tail.
    pub fn bind(&mut self, r: Q) -> Result<(), Error> {
        if self.local.remaining == 0 {
            return Err(Error::Finished);
        }
        if matches!(self.local.pending, Pending::Ready) {
            return Err(Error::MissingRound);
        }
        if self.shards > 1 && matches!(self.local.tables, Tables::Initial(_)) {
            self.start(r);
            return Ok(());
        }
        for worker in &mut self.workers {
            worker.bind(r);
        }
        self.local.bind(r)?;
        if !self.workers.is_empty() && !large_enough(&self.local, self.min_pairs) {
            self.join();
        }
        Ok(())
    }

    /// Returns all input evaluations, or [`Error::Incomplete`] before the last bind.
    ///
    /// Uses the same order and output space as [`Prover::finish`].
    pub fn finish(self) -> Result<Vec<Q>, Error> {
        self.local.finish()
    }

    fn start(&mut self, r: Q) {
        let Tables::Initial(inputs) = self.local.tables else {
            unreachable!()
        };
        let local_vars = self.local.remaining - 1 - self.shards.ilog2() as usize;
        let width = 2usize << local_vars;
        let mut parts: Vec<_> = (0..self.shards).map(|_| Vec::new()).collect();
        for_each(
            self.shards,
            parts.iter_mut().enumerate(),
            |(id, columns)| {
                let range = id * width..(id + 1) * width;
                *columns = inputs
                    .iter()
                    .map(|t| fold_range(t, range.clone(), r))
                    .collect();
            },
        );
        let mut parts = parts.into_iter();
        let circuit = self.local.circuit;
        let plan = Plan {
            remaining: local_vars,
            min_pairs: self.min_pairs,
            options: self.local.options,
            strategy: self.local.strategy,
            track_sum: self.local.track_sum,
        };
        self.local = plan.prover(circuit, parts.next().expect("caller range"));
        let shared = Arc::new(circuit.clone());
        self.workers = parts
            .map(|part| {
                Worker::start(
                    plan,
                    circuit,
                    part,
                    Remote::spawn(plan, Arc::clone(&shared)),
                )
            })
            .collect();
    }

    // High-coordinate ranges concatenate in increasing order. The first
    // tail scan recomputes all coefficients without using a local claim.
    fn join(&mut self) {
        let remaining = self.local.remaining + self.shards.ilog2() as usize;
        let mut merged: Vec<_> = (0..self.local.circuit.input_count())
            .map(|_| Vec::with_capacity(1usize << remaining))
            .collect();
        let mut append = |columns: Vec<Mle<Q>>| {
            for (out, t) in merged.iter_mut().zip(columns) {
                out.extend_from_slice(t.evaluations());
            }
        };
        append(take_columns(&mut self.local));
        for worker in self.workers.drain(..) {
            append(worker.finish());
        }
        self.local.tables = Tables::Uniform(
            merged
                .into_iter()
                .map(|v| Mle::from_evaluations(v).expect("merged power of two"))
                .collect(),
        );
        self.local.remaining = remaining;
        self.local.claim = None;
    }
}

// Shards differ only in their high coordinates. Each tracks its own sum.
// Reusing the public sum inside a shard would reconstruct the wrong linear term.
#[derive(Clone, Copy)]
struct Plan {
    remaining: usize,
    min_pairs: usize,
    options: Options,
    strategy: Strategy,
    track_sum: bool,
}

impl Plan {
    fn prover(self, circuit: &Circuit<Q>, columns: Vec<Mle<Q>>) -> Prover<'_> {
        Prover {
            circuit,
            tables: Tables::Uniform(columns),
            remaining: self.remaining,
            options: self.options,
            strategy: self.strategy,
            track_sum: self.track_sum,
            claim: None,
            pending: Pending::Ready,
            cached: None,
            workers: Workers::SERIAL,
        }
    }
}

fn large_enough(p: &Prover<'_>, min_pairs: usize) -> bool {
    p.remaining > 0 && (1usize << (p.remaining - 1)) >= min_pairs
}

fn take_columns(p: &mut Prover<'_>) -> Vec<Mle<Q>> {
    let Tables::Uniform(columns) = &mut p.tables else {
        unreachable!()
    };
    core::mem::take(columns)
}

fn fold_range(t: &Table<'_>, range: Range<usize>, r: Q) -> Mle<Q> {
    let values = match t {
        Table::Bit(t) => t.evaluations()[range]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[a, b]| fold_bit(a, b, r))
            .collect(),
        Table::Base(t) => t.evaluations()[range]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[a, b]| Q::embed(a) + r.mul_base(a + b))
            .collect(),
        Table::Extension(t) => t.evaluations()[range]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[a, b]| a + r * (a + b))
            .collect(),
    };
    Mle::from_evaluations(values).expect("folded power of two")
}

enum Worker<'a> {
    Local(Box<Prover<'a>>),
    Remote(Remote),
}

impl<'a> Worker<'a> {
    // Keep ownership of the columns until the OS accepts the thread.
    fn start(
        plan: Plan,
        circuit: &'a Circuit<Q>,
        columns: Vec<Mle<Q>>,
        launched: std::io::Result<(Sender<Vec<Mle<Q>>>, Remote)>,
    ) -> Self {
        match launched {
            Ok((start, worker)) => {
                start.send(columns).expect("started worker");
                Self::Remote(worker)
            }
            Err(_) => Self::Local(Box::new(plan.prover(circuit, columns))),
        }
    }

    fn message(&mut self) -> RoundPolynomial<Q> {
        match self {
            Self::Remote(w) => w.messages.recv().expect("worker message"),
            Self::Local(p) => p.round_polynomial().expect("local round"),
        }
    }

    fn bind(&mut self, r: Q) {
        match self {
            Self::Remote(w) => w
                .bind
                .as_ref()
                .expect("active worker")
                .send(r)
                .expect("worker challenge"),
            Self::Local(p) => p.bind(r).expect("local challenge"),
        }
    }

    fn finish(self) -> Vec<Mle<Q>> {
        match self {
            Self::Remote(mut w) => w
                .thread
                .take()
                .expect("active worker")
                .join()
                .expect("completed worker"),
            Self::Local(mut p) => take_columns(&mut p),
        }
    }
}

struct Remote {
    bind: Option<Sender<Q>>,
    messages: Receiver<RoundPolynomial<Q>>,
    thread: Option<JoinHandle<Vec<Mle<Q>>>>,
}

impl Remote {
    // At most one response and one challenge are outstanding per range.
    fn spawn(plan: Plan, copy: Arc<Circuit<Q>>) -> std::io::Result<(Sender<Vec<Mle<Q>>>, Self)> {
        let (start, input) = mpsc::channel();
        let (bind, challenges) = mpsc::channel();
        let (respond, messages) = mpsc::channel();
        let join = thread::Builder::new().spawn(move || {
            let Ok(columns) = input.recv() else {
                return Vec::new();
            };
            let mut p = plan.prover(&copy, columns);
            while large_enough(&p, plan.min_pairs) {
                let message = p.round_polynomial().expect("worker round");
                if respond.send(message).is_err() {
                    break;
                }
                let Ok(r) = challenges.recv() else {
                    break;
                };
                p.bind(r).expect("worker challenge");
            }
            take_columns(&mut p)
        })?;
        // If a launch is abandoned, drop the input sender before joining.
        Ok((
            start,
            Self {
                bind: Some(bind),
                messages,
                thread: Some(join),
            },
        ))
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        // Closing the input first also releases a worker waiting for a challenge.
        drop(self.bind.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn local_fallback_and_remote_ranges_have_identical_transcripts() {
        let c = Circuit::from_products(1, &[(Q::ONE, &[0, 0])]).unwrap();
        let plan = Plan {
            remaining: 3,
            min_pairs: 1,
            options: Options::default(),
            strategy: Strategy::Direct(Direct::Scalar),
            track_sum: false,
        };
        let column = Mle::from_evaluations(vec![
            Q::ZERO,
            Q::ONE,
            Q::ONE,
            Q::ONE,
            Q::ONE,
            Q::ZERO,
            Q::ONE,
            Q::ONE,
        ])
        .unwrap();
        // Even a launch dropped before input transfer must release the worker.
        drop(Remote::spawn(plan, Arc::new(c.clone())));
        let failed = Err(std::io::ErrorKind::WouldBlock.into());
        let mut local = Worker::start(plan, &c, vec![column.clone()], failed);
        assert!(matches!(local, Worker::Local(_)));
        let mut worker = Worker::start(
            plan,
            &c,
            vec![column],
            Remote::spawn(plan, Arc::new(c.clone())),
        );
        for r in [Q::ZERO, Q::ONE, Q::ZERO] {
            assert_eq!(local.message(), worker.message());
            local.bind(r);
            worker.bind(r);
        }
        assert_eq!(
            local.finish()[0].evaluations(),
            worker.finish()[0].evaluations()
        );
    }

    #[test]
    fn shard_owners_persist_until_the_serial_tail() {
        let c = Circuit::from_products(1, &[(Q::ONE, &[0, 0])]).unwrap();
        let column = Mle::from_evaluations(vec![Q::ONE; 256]).unwrap();
        let tables = [Table::Extension(&column)];
        let (_, mut p) = Prover::prepare_pooled(&c, 8, &tables, Direct::Simd, 5, 3).unwrap();
        assert_eq!(p.shards, 4);
        assert!(p.workers.is_empty());
        // A failed spawn runs the same range on the caller. In either case
        // the owner remains the same until the ranges join.
        let owners = |p: &PooledProver<'_>| {
            p.workers
                .iter()
                .map(|worker| match worker {
                    Worker::Remote(w) => Some(w.thread.as_ref().unwrap().thread().id()),
                    Worker::Local(_) => None,
                })
                .collect::<Vec<_>>()
        };
        p.round_polynomial().unwrap();
        p.bind(Q::ZERO).unwrap();
        let expected = owners(&p);
        assert_eq!(expected.len(), 3);
        // Each shard starts with 32 values. A three-pair minimum means the
        // last local scan uses four pairs. Four entries per range remain.
        for remaining in [5, 4, 3] {
            assert_eq!(p.local.remaining, remaining);
            assert_eq!(owners(&p), expected);
            p.round_polynomial().unwrap();
            p.bind(Q::ONE).unwrap();
        }
        assert!(p.workers.is_empty());
        assert_eq!(p.local.remaining, 4);
        for _ in 0..4 {
            p.round_polynomial().unwrap();
            p.bind(Q::ONE).unwrap();
        }
        assert_eq!(p.finish().unwrap(), [Q::ONE]);
    }
}
