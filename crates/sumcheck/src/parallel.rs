//! Optional scoped CPU workers for ordinary prover messages and separate folds.

use core::ops::Range;
use std::{sync::Mutex, thread};

use super::{Accumulator, Circuit, Error, Prover, Q, RoundPolynomial, Table, Tables};
use alloc::vec::Vec;

const MAX_THREADS: usize = 16;
const DEFAULT_PAIRS: usize = 2048;

#[derive(Clone, Copy)]
pub(super) struct Workers {
    threads: usize,
    min_pairs: usize,
}

impl Workers {
    pub(super) const SERIAL: Self = Self {
        threads: 1,
        min_pairs: DEFAULT_PAIRS,
    };

    fn count(self, entries: usize, columns: usize) -> usize {
        if columns == 0 {
            return 1;
        }
        self.threads.min(entries / 2 / self.min_pairs).max(1)
    }
}

// Pull each job under the lock, release it before the scan or fold. If
// spawning fails, the caller and any threads already running drain the queue.
fn for_each<T>(count: usize, jobs: impl Iterator<Item = T> + Send, apply: impl Fn(T) + Sync) {
    let queue = Mutex::new(jobs);
    let work = || loop {
        let next = queue.lock().expect("worker queue").next();
        let Some(job) = next else { break };
        apply(job);
    };
    thread::scope(|scope| {
        for _ in 1..count {
            if thread::Builder::new().spawn_scoped(scope, work).is_err() {
                break;
            }
        }
        work();
    });
}

// A suffix owns an even-odd pair. Partition in units of pairs, including
// uneven ranges when the worker count is not a power of two.
fn reduce<T: Send>(
    count: usize,
    entries: usize,
    scan: impl Fn(Range<usize>) -> T + Sync,
    merge: impl Fn(&mut T, T),
) -> T {
    let pairs = entries / 2;
    let boundary = |i: usize| 2 * (i * (pairs / count) + i.min(pairs % count));
    let mut parts: Vec<_> = (0..count).map(|_| None).collect();
    for_each(count, parts.iter_mut().enumerate(), |(i, part)| {
        *part = Some(scan(boundary(i)..boundary(i + 1)));
    });
    let mut parts = parts
        .into_iter()
        .map(|p| p.expect("completed suffix range"));
    let mut sum = parts.next().expect("nonzero worker count");
    for part in parts {
        merge(&mut sum, part);
    }
    sum
}

impl<'a> Prover<'a> {
    /// Enables up to `count` CPU threads, including the caller.
    ///
    /// Available with the `parallel` feature. Accepts 1 through 16 threads.
    /// Uses at least 2,048 suffix pairs per message worker. Each worker
    /// uses private round scratch. Separate folds distribute whole columns.
    /// Requesting workers, even one, disables automatic slice scans.
    /// Explicit [`Self::direct`] selections keep their serial slice scans.
    /// Fused binds and already prepared messages remain unchanged. If a
    /// thread cannot start, the remaining workers finish all jobs.
    pub fn with_workers(self, count: usize) -> Result<Self, Error> {
        self.with_worker_cutoff(count, DEFAULT_PAIRS)
    }

    /// Configures the thread limit and minimum suffix pairs per worker.
    ///
    /// Returns [`Error::ResourceLimit`] for zero pairs or a count outside
    /// `1..=16`. Uses the serial path when fewer than two workers fit.
    /// Uses the slice policy of [`Self::with_workers`]. This changes
    /// future computation only and allocates nothing.
    pub fn with_worker_cutoff(mut self, count: usize, min_pairs: usize) -> Result<Self, Error> {
        if !(1..=MAX_THREADS).contains(&count) || min_pairs == 0 {
            return Err(Error::ResourceLimit);
        }
        if matches!(self.strategy, super::Strategy::Automatic(_)) {
            self.strategy = super::Strategy::Ordinary;
        }
        self.workers = Workers {
            threads: count,
            min_pairs,
        };
        Ok(self)
    }

    /// Computes the sum and caches the first round with optional CPU workers.
    ///
    /// Uses [`Self::prepare`] semantics and [`Self::with_workers`] limits,
    /// including one set of round scratch per active suffix range. Computing
    /// the first message does not authorize binding before its delivery.
    pub fn prepare_parallel(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
        count: usize,
    ) -> Result<(Q, Self), Error> {
        Self::new(circuit, num_vars, tables)?
            .with_workers(count)?
            .prepare_first()
    }

    pub(super) fn parallel_message(&self, entries: usize) -> Option<RoundPolynomial<Q>> {
        let count = self.workers.count(entries, self.circuit.input_count());
        if count == 1 {
            return None;
        }
        if let Tables::Initial(columns) = &self.tables
            && self.options.native
        {
            let sum = reduce(
                count,
                entries,
                |range| crate::kernels::mixed::compute_range(self.circuit, columns, range),
                |sum, part| {
                    for (dst, x) in sum.iter_mut().zip(part) {
                        *dst += x;
                    }
                },
            );
            return Some(RoundPolynomial::from_coefficients(sum));
        }
        let accumulated = reduce(
            count,
            entries,
            |range| {
                let mut local = Accumulator::new(self.circuit, self.options, self.claim);
                self.tables.scan(range, |pairs| local.push(pairs));
                local
            },
            Accumulator::merge,
        );
        // A single finish interpolates or reconstructs against the global claim.
        Some(accumulated.finish())
    }

    pub(super) fn parallel_fold(&mut self, r: Q) -> bool {
        let columns = self.circuit.input_count();
        let count = self
            .workers
            .count(1 << self.remaining, columns)
            .min(columns);
        if count < 2 {
            return false;
        }
        match &mut self.tables {
            Tables::Initial(tables) => {
                let mut output: Vec<_> = (0..columns).map(|_| None).collect();
                for_each(count, output.iter_mut().zip(tables.iter()), |(dst, src)| {
                    *dst = Some(src.first_fold(r));
                });
                self.tables = Tables::Uniform(
                    output
                        .into_iter()
                        .map(|x| x.expect("completed column"))
                        .collect(),
                );
            }
            Tables::Uniform(tables) => {
                for_each(count, tables.iter_mut(), |column| {
                    column.fold_in_place(r).expect("a remaining variable");
                });
            }
            Tables::Fused(_) => unreachable!("fused binds retain serial order"),
        }
        true
    }
}
