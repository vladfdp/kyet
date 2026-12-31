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
    direct: bool,
}

impl Workers {
    pub(super) const SERIAL: Self = Self {
        threads: 1,
        min_pairs: DEFAULT_PAIRS,
        direct: false,
    };

    // A SIMD job owns whole two-pair blocks. Round the minimum up
    // to blocks before partitioning, even for an odd minimum.
    pub(super) fn direct_count(self, entries: usize, mode: crate::Direct) -> usize {
        if !self.direct || self.threads == 1 {
            return 1;
        }
        let width = if mode == crate::Direct::Simd && entries >= 4 {
            2
        } else {
            1
        };
        let blocks = entries / 2 / width;
        self.threads
            .min(blocks / self.min_pairs.div_ceil(width))
            .max(1)
    }

    fn count(self, entries: usize, columns: usize) -> usize {
        if columns == 0 {
            return 1;
        }
        self.threads.min(entries / 2 / self.min_pairs).max(1)
    }
}

// Pull each job under the lock, release it before the scan or fold. If
// spawning fails, the caller and any threads already running drain the queue.
pub(super) fn for_each<T>(
    count: usize,
    jobs: impl Iterator<Item = T> + Send,
    apply: impl Fn(T) + Sync,
) {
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
    reduce_blocks(
        count,
        entries / 2,
        |pairs| scan(2 * pairs.start..2 * pairs.end),
        merge,
    )
}

// Partition whole blocks. The caller chooses the block size and maps the
// resulting indices back to its input slices.
pub(crate) fn reduce_blocks<T: Send>(
    count: usize,
    blocks: usize,
    scan: impl Fn(Range<usize>) -> T + Sync,
    merge: impl Fn(&mut T, T),
) -> T {
    debug_assert!((1..=blocks).contains(&count));
    let boundary = |i: usize| i * (blocks / count) + i.min(blocks % count);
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

#[cfg(test)]
#[test]
fn explicit_scan_limits_use_whole_simd_blocks() {
    use crate::Direct::{Deferred, Scalar, Simd};
    let mut policy = Workers {
        threads: 8,
        min_pairs: 3,
        direct: false,
    };
    assert_eq!(policy.direct_count(32, Simd), 1);
    policy.direct = true;
    assert_eq!(policy.direct_count(32, Scalar), 5);
    assert_eq!(policy.direct_count(32, Deferred), 5);
    assert_eq!(policy.direct_count(32, Simd), 4);
    policy.min_pairs = 1;
    assert_eq!(policy.direct_count(32, Simd), 8);
    assert_eq!(policy.direct_count(4, Simd), 1);
    assert_eq!(policy.direct_count(2, Simd), 1);
    policy.min_pairs = usize::MAX;
    assert_eq!(policy.direct_count(32, Simd), 1);
}

impl<'a> Prover<'a> {
    /// Enables up to `count` CPU threads, including the caller.
    ///
    /// Available with the `parallel` feature. Accepts 1 through 16 threads.
    /// Uses at least 2,048 suffix pairs per message worker. Each worker
    /// uses private round scratch. Separate folds distribute whole columns.
    /// Automatic typed scans retain their kernel and partition whole
    /// blocks. If only one block range fits, the same kernel runs serially.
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
        self.workers = Workers {
            threads: count,
            min_pairs,
            direct: matches!(self.strategy, super::Strategy::Automatic(_)),
        };
        Ok(self)
    }

    /// Enables parallel typed scans and folds on an explicit direct prover.
    ///
    /// Available with the `parallel` feature. Start with [`Self::direct`] or
    /// [`Self::prepare_direct`]. Returns [`Error::InvalidGate`] for other
    /// strategies. The count and minimum suffix pairs per worker have the
    /// same limits and errors as [`Self::with_worker_cutoff`]. SIMD jobs
    /// round the minimum up to a whole pair of suffixes. Unsupported roots
    /// or field layouts use the ordinary worker fallback.
    ///
    /// Only future scans change. A prepared message is still delivered
    /// before binding. Each parallel typed scan saves four extension scalars
    /// per range plus job metadata and uses up to `count - 1` thread stacks.
    /// Calling [`Self::with_workers`] or [`Self::with_worker_cutoff`] later
    /// restores serial typed scans without changing the explicit kernel.
    pub fn with_direct_workers(self, count: usize, min_pairs: usize) -> Result<Self, Error> {
        let mut p = self.with_worker_cutoff(count, min_pairs)?;
        if !matches!(p.strategy, super::Strategy::Direct(_)) {
            return Err(Error::InvalidGate);
        }
        p.workers.direct = true;
        Ok(p)
    }

    /// Computes the sum and prepares a direct first message with CPU workers.
    ///
    /// Uses the inputs and protocol order of [`Self::prepare_direct`] and
    /// the worker settings, errors and scratch of [`Self::with_direct_workers`].
    /// The caller still delivers the prepared message before binding.
    pub fn prepare_direct_parallel(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
        mode: crate::Direct,
        count: usize,
        min_pairs: usize,
    ) -> Result<(Q, Self), Error> {
        Self::direct(circuit, num_vars, tables, None, mode)?
            .with_direct_workers(count, min_pairs)?
            .prepare_first()
    }

    /// Starts a prover using general accumulators and the supplied worker limit.
    ///
    /// The table and shape checks match [`Self::new`]. A supplied sum must
    /// be correct, as for [`Self::with_claim`]. Preserves graph scheduling,
    /// native and product choices, but disables automatic typed slice scans.
    /// This is useful for comparisons and controlling scratch allocation.
    /// Uses the worker limits and per-range scratch of [`Self::with_workers`].
    pub fn generic(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
        claim: Option<Q>,
        count: usize,
    ) -> Result<Self, Error> {
        let mut p =
            Self::with_options(circuit, num_vars, tables, super::Options::default(), claim)?;
        p.options = super::Options::selected(circuit, tables, claim.is_some());
        p.track_sum = p.options.needs_claim();
        p.with_workers(count)
    }

    /// Derives the sum and caches the first round with [`Self::generic`].
    ///
    /// The checks and worker scratch are the same as for [`Self::generic`].
    /// The prepared polynomial must still be delivered before binding.
    pub fn prepare_generic_parallel(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
        count: usize,
    ) -> Result<(Q, Self), Error> {
        Self::generic(circuit, num_vars, tables, None, count)?.prepare_first()
    }

    /// Computes the sum and caches the first round with optional CPU workers.
    ///
    /// Uses [`Self::prepare`] semantics and [`Self::with_workers`] limits,
    /// including one set of round scratch per active suffix range.
    /// Automatic typed scans keep four extension scalars per range plus
    /// job metadata. Computing the first message does not authorize
    /// binding before its delivery.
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
