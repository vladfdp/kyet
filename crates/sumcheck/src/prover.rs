use alloc::{vec, vec::Vec};

use kyet_field::{Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};

use crate::{
    Circuit, Error, RoundPolynomial, Table, inputs,
    kernels::{Accumulator, Options},
};

#[path = "masked.rs"]
mod masked;
#[path = "monomial.rs"]
mod monomial;
#[cfg(feature = "parallel")]
#[path = "parallel.rs"]
mod parallel;
#[cfg(feature = "parallel")]
pub(crate) use parallel::reduce_blocks;
#[cfg(feature = "parallel")]
#[path = "pool.rs"]
mod pool;
#[cfg(feature = "parallel")]
pub use pool::PooledProver;

pub use masked::{MaskDelay, MaskedProver};
pub use monomial::Monomial;

#[derive(Clone, Copy)]
enum Strategy {
    Ordinary,
    Automatic(crate::Direct),
    Direct(crate::Direct),
    Monomial(Monomial),
}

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
    cached: Option<RoundPolynomial<Q>>,
    strategy: Strategy,
    track_sum: bool,
    #[cfg(feature = "parallel")]
    workers: parallel::Workers,
}

// Restrict the default to the Apple desktop target with the field crate's
// compile-time PMULL requirements. Explicit Direct variants remain portable.
const APPLE_PMULL: bool = cfg!(all(
    target_arch = "aarch64",
    target_vendor = "apple",
    target_os = "macos",
    target_feature = "aes",
    target_feature = "neon"
));

// These are the input field combinations measured for the complete proof.
// Use input IDs at the designated root, including repeats and permutations.
fn measured_product(circuit: &Circuit<Q>, root: usize, tables: &[Table<'_>]) -> bool {
    use Table::*;
    if let Some([a, b]) = crate::kernels::product(circuit, root) {
        return matches!((tables[a], tables[b]), (Base(_), Base(_)));
    }
    let Some(ids) = crate::kernels::triple_at(circuit, root) else {
        return false;
    };
    let mut factors = ids.map(|id| tables[id]);
    factors.sort_unstable_by_key(|t| match t {
        Bit(_) => 0,
        Base(_) => 1,
        Extension(_) => 2,
    });
    matches!(
        factors,
        [Base(_), Base(_), Base(_)]
            | [Extension(_), Extension(_), Extension(_)]
            | [Bit(_), Base(_), Extension(_)]
    )
}

enum Pending {
    Ready,
    Sent,
    Track(RoundPolynomial<Q>),
}

enum Tables<'a> {
    Initial(&'a [Table<'a>]),
    Uniform(Vec<Mle<Q>>),
    Fused(Vec<Vec<Q>>),
}

impl Tables<'_> {
    /// Supplies all columns of one suffix at a time, in input ID order.
    fn scan(&self, entries: core::ops::Range<usize>, mut push: impl FnMut(&[(Q, Q)])) {
        fn visit<T>(
            columns: &[T],
            entries: core::ops::Range<usize>,
            mut pair: impl FnMut(&T, usize) -> (Q, Q),
            push: &mut impl FnMut(&[(Q, Q)]),
        ) {
            // With no inputs a constant repeats an even number of times
            // until the last round, cancelling in characteristic two.
            if columns.is_empty() && entries.len() > 2 {
                return;
            }
            let mut pairs = vec![(Q::ZERO, Q::ZERO); columns.len()];
            for i in entries.step_by(2) {
                for (slot, column) in pairs.iter_mut().zip(columns) {
                    *slot = pair(column, i);
                }
                push(&pairs);
            }
        }

        match self {
            Self::Fused(_) => unreachable!("a fused binding always caches the next message"),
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
    /// Borrows the inputs and selects CPU kernels without an initial sum.
    ///
    /// Direct squares sum each endpoint column before squaring. Other
    /// direct quadratics start with three products per suffix. After binding,
    /// direct quadratic and cubic roots use the previous message to recover
    /// the running sum. General graphs can use native first-message arithmetic
    /// and equal-operand squares. Construction allocates nothing.
    ///
    /// Direct products may be wrapped in additions or multiplications by
    /// literal constants, in either operand order. On Apple Silicon macOS
    /// with target-wide AES and NEON, proofs of eight or more variables
    /// prefer [`crate::Direct::Simd`] for
    /// products of two base, three base, three extension, or one bit, one
    /// base and one extension input. Repeated inputs are allowed. Worker
    /// configuration retains the selected kernel, including serial tails.
    ///
    /// Rejects inconsistent input counts or dimensions and unrepresentable
    /// working sizes. The explicit variable count also covers input-free circuits.
    pub fn new(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
    ) -> Result<Self, Error> {
        Self::selected(circuit, num_vars, tables, None, None)
    }

    /// Computes the Boolean sum and prepares the first message in one scan.
    ///
    /// Checks the same inputs as [`Self::new`]. On a nonempty point, the
    /// prover retains the computed polynomial until [`Self::round_polynomial`].
    /// Its endpoint sum is the sum over the cube. Zero variables return the
    /// scalar circuit value directly, with no pending message. Uses first-round
    /// scratch or one input row and one scalar per gate for zero variables.
    ///
    /// This helps a producer compute its statement. The verifier still starts
    /// with the independently agreed claim and checks the final openings.
    pub fn prepare(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
    ) -> Result<(Q, Self), Error> {
        Self::new(circuit, num_vars, tables)?.prepare_first()
    }

    fn prepare_first(mut self) -> Result<(Q, Self), Error> {
        let sum = if self.remaining == 0 {
            let Tables::Initial(tables) = &self.tables else {
                unreachable!("only a fresh prover can prepare its first round");
            };
            crate::initial_claim(self.circuit, 0, tables)?
        } else {
            let message = self.compute_message();
            // The constant cancels between g(0) and g(1) in characteristic two.
            let sum = message
                .coefficients()
                .iter()
                .skip(1)
                .fold(Q::ZERO, |s, &x| s + x);
            self.cached = Some(message);
            sum
        };
        Ok((sum, self))
    }

    /// Starts with the selected kernels and a known, correct Boolean sum.
    ///
    /// Uses the same checks as [`Self::new`]. Direct product kernels may
    /// use this sum for reconstruction even in the first round. The caller
    /// is responsible for its correctness. The prover does not scan input
    /// values to obtain the sum. The target and product selection rules
    /// match [`Self::new`].
    pub fn with_claim(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
        claim: Q,
    ) -> Result<Self, Error> {
        Self::selected(circuit, num_vars, tables, Some(claim), None)
    }

    fn selected(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
        claim: Option<Q>,
        requested: Option<crate::Direct>,
    ) -> Result<Self, Error> {
        let mut prover = Self::with_options(circuit, num_vars, tables, Options::default(), claim)?;
        prover.options = Options::selected(circuit, tables, claim.is_some());
        let wrapper = matches!(circuit.degree_bound(), 2 | 3)
            .then(|| crate::direct::affine::Affine::peel(circuit));
        let root = wrapper.map_or(circuit.output(), |affine| affine.id);
        prover.strategy = match requested {
            Some(mode) => Strategy::Direct(mode),
            None if APPLE_PMULL && num_vars >= 8 && measured_product(circuit, root, tables) => {
                Strategy::Automatic(crate::Direct::Simd)
            }
            None if crate::kernels::product(circuit, root).is_some_and(|[i, j]| i == j) => {
                Strategy::Automatic(crate::Direct::Scalar)
            }
            None => Strategy::Ordinary,
        };
        // A square, a zero multiplier and a permanent graph fallback have
        // no use for a cloned message. A typed product may use its sum
        // after widening even when the initial input layout is unsupported.
        prover.track_sum = match prover.strategy {
            Strategy::Direct(_) | Strategy::Automatic(_) => {
                wrapper.is_some_and(|affine| !affine.scale.is_zero())
                    && (crate::kernels::product(circuit, root).is_some_and(|[i, j]| i != j)
                        || crate::kernels::triple_at(circuit, root).is_some())
            }
            _ => prover.options.needs_claim(),
        };
        Ok(prover)
    }

    /// Tries typed slices for a direct quadratic or cubic, including constant wrappers.
    ///
    /// The input checks and fallback match [`Self::new`]. If `sum` is
    /// provided it must be correct, as for [`Self::with_claim`]. A
    /// recognized root needs only fixed-size arithmetic scratch and
    /// a three- or four-coefficient result. With CPU workers enabled,
    /// ordinary worker settings affect separate folds and fallback
    /// scans. Call `with_direct_workers` to split eligible scans as well.
    pub fn direct(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
        sum: Option<Q>,
        mode: crate::Direct,
    ) -> Result<Self, Error> {
        Self::selected(circuit, num_vars, tables, sum, Some(mode))
    }

    /// Returns the sum and undelivered first round using typed product slices.
    ///
    /// Uses the same inputs, errors and round order as [`Self::prepare`],
    /// and the fallback and scratch of [`Self::direct`].
    pub fn prepare_direct(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
        mode: crate::Direct,
    ) -> Result<(Q, Self), Error> {
        Self::direct(circuit, num_vars, tables, None, mode)?.prepare_first()
    }

    /// Uses full convolution and separate folds for every round.
    ///
    /// Checks the same inputs as [`Self::new`]. This portable reference
    /// never reads a hint or infers coefficients from the running sum.
    pub fn reference(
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
            cached: None,
            strategy: Strategy::Ordinary,
            track_sum: options.needs_claim(),
            #[cfg(feature = "parallel")]
            workers: parallel::Workers::SERIAL,
        })
    }

    /// Returns the full round polynomial in ascending coefficient order.
    ///
    /// The reference allocates gate scratch, a pair per input and a root
    /// accumulator. Native gates use separate typed buffers. Direct products
    /// use fixed-size accumulators and fusion delivers its cached message.
    /// No suffix loop allocates. Returns an error if a message awaits binding
    /// or all variables have been bound.
    pub fn round_polynomial(&mut self) -> Result<RoundPolynomial<Q>, Error> {
        if self.remaining == 0 {
            return Err(Error::Finished);
        }
        if !matches!(self.pending, Pending::Ready) {
            return Err(Error::PendingRound);
        }
        let message = self.cached.take().unwrap_or_else(|| self.compute_message());
        self.pending = if (self.track_sum || matches!(self.strategy, Strategy::Monomial(_)))
            && self.remaining > 1
        {
            Pending::Track(message.clone())
        } else {
            Pending::Sent
        };
        Ok(message)
    }

    fn compute_message(&self) -> RoundPolynomial<Q> {
        if let Strategy::Monomial(mode) = self.strategy {
            return self.monomial_message(mode);
        }
        if let Strategy::Direct(mode) | Strategy::Automatic(mode) = self.strategy {
            let mode = crate::direct::Scan {
                method: mode,
                #[cfg(feature = "parallel")]
                workers: self.workers.direct_count(1 << self.remaining, mode),
            };
            let result = match &self.tables {
                Tables::Initial(tables) => {
                    crate::direct::message(self.circuit, tables, self.claim, mode)
                }
                Tables::Uniform(tables) => {
                    crate::direct::uniform(self.circuit, tables, self.claim, mode)
                }
                Tables::Fused(_) => unreachable!("slice scans require separate folds"),
            };
            if let Some(message) = result {
                return message;
            }
        }
        let entries = 1 << self.remaining;
        #[cfg(feature = "parallel")]
        if let Some(message) = self.parallel_message(entries) {
            return message;
        }
        match &self.tables {
            Tables::Initial(columns) if self.options.native => {
                crate::kernels::mixed::compute(self.circuit, columns, entries)
            }
            tables => {
                let mut round = Accumulator::new(self.circuit, self.options, self.claim);
                tables.scan(0..entries, |pairs| round.push(pairs));
                round.finish()
            }
        }
    }

    /// Binds the next low coordinate after sending the corresponding message.
    ///
    /// Returns an error before a message or after the final challenge. For
    /// length `N` inputs the first call allocates `N/2` extension elements
    /// per column. Later calls fold in place and retain those capacities.
    /// Fusion also runs the next accumulator and retains its polynomial
    /// until delivery, except on the terminal fold.
    pub fn bind(&mut self, r: Q) -> Result<(), Error> {
        if self.remaining == 0 {
            return Err(Error::Finished);
        }
        self.claim = match core::mem::replace(&mut self.pending, Pending::Ready) {
            Pending::Ready => return Err(Error::MissingRound),
            Pending::Sent => None,
            Pending::Track(g) => Some(g.evaluate(r)),
        };
        if self.options.fuse {
            self.bind_fused(r);
        } else {
            self.bind_separate(r);
        }
        self.remaining -= 1;
        Ok(())
    }

    fn bind_separate(&mut self, r: Q) {
        #[cfg(feature = "parallel")]
        if self.parallel_fold(r) {
            return;
        }
        match &mut self.tables {
            Tables::Fused(_) => unreachable!("options are fixed at construction"),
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
    }

    // A cached polynomial stays private until the caller requests the message.
    fn bind_fused(&mut self, r: Q) {
        use crate::kernels::fused;
        let entries = 1 << self.remaining;
        let mut next =
            (entries > 2).then(|| Accumulator::new(self.circuit, self.options, self.claim));
        let consume = |pairs: &[(Q, Q)]| {
            next.as_mut()
                .expect("terminal fold has no suffix")
                .push(pairs);
        };
        match &mut self.tables {
            Tables::Initial(columns) => {
                self.tables = Tables::Fused(fused::first(columns, entries, r, consume));
            }
            Tables::Fused(columns) => fused::later(columns, entries, r, consume),
            Tables::Uniform(_) => unreachable!("options are fixed at construction"),
        }
        self.cached = next.map(Accumulator::finish);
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
            Tables::Fused(tables) => tables.iter().map(|t| t[0]).collect(),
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
    fn only_a_product_that_can_use_a_claim_keeps_the_message() {
        use crate::{Direct, Gate::*};
        let table = Mle::from_evaluations(vec![Q::ONE; 4]).unwrap();
        let columns = [Table::Extension(&table); 2];
        // (X+1)Y is not XY+1. A square and a zero scale also require no hint.
        for (root, track) in [(4, false), (5, true), (6, false), (7, true), (9, false)] {
            let gates = vec![
                Input(0),
                Input(1),
                Constant(Q::ONE),
                Add(0, 2),
                Mul(3, 1),
                Mul(0, 1),
                Mul(0, 0),
                Add(5, 2),
                Constant(Q::ZERO),
                Mul(8, 5),
            ];
            let c = Circuit::new(2, gates, root).unwrap();
            let mut p = Prover::direct(&c, 2, &columns, None, Direct::Scalar).unwrap();
            p.round_polynomial().unwrap();
            assert_eq!(matches!(p.pending, Pending::Track(_)), track);
        }
    }

    #[cfg(feature = "parallel")]
    #[test]
    fn benchmark_controls_keep_generic_execution() {
        let c = Circuit::from_products(1, &[(Q::ONE, &[0, 0])]).unwrap();
        let column = Mle::from_evaluations(vec![Q::ONE; 1 << 14]).unwrap();
        let tables = [Table::Extension(&column)];
        for count in [1, 4] {
            let (s, ordinary) = Prover::prepare_generic_parallel(&c, 14, &tables, count).unwrap();
            let (t, automatic) = Prover::prepare_parallel(&c, 14, &tables, count).unwrap();
            assert_eq!(s, t);
            assert!(matches!(automatic.strategy, Strategy::Automatic(_)));
            assert!(matches!(ordinary.strategy, Strategy::Ordinary));
            for hint in [None, Some(s)] {
                let p = Prover::generic(&c, 14, &tables, hint, count).unwrap();
                assert!(matches!(p.strategy, Strategy::Ordinary));
            }
        }
    }

    #[test]
    fn automatic_slice_selection_requires_a_measured_root_and_target() {
        use crate::{Direct, Gate::*};
        // Literal scalings and offsets qualify. A fourth variable factor does not.
        let gates = vec![
            Input(2),
            Input(0),
            Input(1),
            Mul(0, 1),
            Mul(3, 2),
            Mul(2, 3),
            Mul(1, 1),
            Constant(Q::ONE),
            Mul(3, 7),
            Add(4, 7),
            Mul(4, 2),
        ];
        for n in [7, 8] {
            let count = 1 << n;
            let bits = Mle::from_evaluations(vec![F2::ONE; count]).unwrap();
            let base = Mle::from_evaluations(vec![Binary64::ONE; count]).unwrap();
            let wide = Mle::from_evaluations(vec![Q::ONE; count]).unwrap();
            let f = Table::Bit(&bits);
            let b = Table::Base(&base);
            let q = Table::Extension(&wide);
            for (root, tables, eligible) in [
                (3, [b, f, b], true),
                (6, [b, q, f], true),
                (4, [b, b, b], true),
                (5, [q, q, q], true),
                (4, [f, b, q], true),
                (5, [q, f, b], true),
                (3, [q, b, b], false),
                (3, [q, b, q], false),
                (4, [b, b, q], false),
                (5, [f, f, q], false),
                (8, [b, b, b], true),
                (9, [b, b, b], true),
                (10, [b, b, b], false),
            ] {
                let c = Circuit::new(3, gates.clone(), root).unwrap();
                let product = crate::direct::affine::Affine::peel(&c).id;
                assert_eq!(measured_product(&c, product, &tables), eligible);
                let active = eligible && APPLE_PMULL && n >= 8;
                let p = Prover::new(&c, n, &tables).unwrap();
                assert_eq!(
                    matches!(p.strategy, Strategy::Automatic(Direct::Simd)),
                    active
                );
                let hinted = Prover::with_claim(&c, n, &tables, Q::ZERO).unwrap();
                assert_eq!(
                    matches!(hinted.strategy, Strategy::Automatic(Direct::Simd)),
                    active
                );
                let reference = Prover::reference(&c, n, &tables).unwrap();
                assert!(matches!(reference.strategy, Strategy::Ordinary));
                let custom =
                    Prover::with_options(&c, n, &tables, Options::default(), None).unwrap();
                assert!(matches!(custom.strategy, Strategy::Ordinary));
                let explicit = Prover::direct(&c, n, &tables, None, Direct::Scalar).unwrap();
                assert!(matches!(
                    explicit.strategy,
                    Strategy::Direct(Direct::Scalar)
                ));
                #[cfg(feature = "parallel")]
                {
                    for (candidate, count, min_pairs) in [
                        (p, 1, 1),
                        (hinted, 4, 3),
                        (Prover::new(&c, n, &tables).unwrap(), 4, usize::MAX),
                    ] {
                        let parallel = candidate.with_worker_cutoff(count, min_pairs).unwrap();
                        assert_eq!(
                            matches!(parallel.strategy, Strategy::Automatic(Direct::Simd)),
                            active
                        );
                        assert_eq!(
                            parallel.workers.direct_count(1 << n, Direct::Simd),
                            if matches!(parallel.strategy, Strategy::Automatic(_)) && min_pairs == 3
                            {
                                4
                            } else {
                                1
                            }
                        );
                    }
                    assert!(matches!(
                        explicit.with_workers(2).unwrap().strategy,
                        Strategy::Direct(Direct::Scalar)
                    ));
                }
            }
        }
    }

    #[test]
    fn selected_slices_match_full_convolution_with_and_without_a_sum() {
        let n = 8;
        let b = |i| Binary64::from_bits(i).unwrap();
        let y = Q::new(Binary64::ZERO, Binary64::ONE);
        let point = [y, Q::ZERO, Q::ONE, y + Q::ONE, y.square(), y, Q::ONE, y];
        let count = 1u64 << n;
        let bits =
            Mle::from_evaluations((0..count).map(|i| F2::from(i % 3 == 2)).collect()).unwrap();
        let base = Mle::from_evaluations((0..count).map(|i| b(i * i + 19)).collect()).unwrap();
        let ext = Mle::from_evaluations((0..count).map(|i| Q::new(b(i), b(3 * i + 1))).collect())
            .unwrap();
        let f = Table::Bit(&bits);
        let a = Table::Base(&base);
        let e = Table::Extension(&ext);
        for (degree, tables) in [
            (2, [a, a, e]),
            (3, [a, a, a]),
            (3, [e, e, e]),
            (3, [e, f, a]),
        ] {
            let c = Circuit::from_products(3, &[(Q::ONE, &[0, 1, 2][..degree])]).unwrap();
            let (sum, prepared) = Prover::prepare(&c, n, &tables).unwrap();
            assert_eq!(sum, crate::initial_claim(&c, n, &tables).unwrap());
            assert_eq!(
                matches!(prepared.strategy, Strategy::Automatic(crate::Direct::Simd)),
                APPLE_PMULL
            );
            let mut reference = Prover::reference(&c, n, &tables).unwrap();
            let mut provers = [
                prepared,
                Prover::new(&c, n, &tables).unwrap(),
                Prover::with_claim(&c, n, &tables, sum).unwrap(),
                #[cfg(feature = "parallel")]
                Prover::prepare_parallel(&c, n, &tables, 1).unwrap().1,
            ];
            for r in point {
                let g = reference.round_polynomial().unwrap();
                for p in &mut provers {
                    assert_eq!(p.bind(r), Err(Error::MissingRound));
                    assert_eq!(p.round_polynomial().unwrap(), g);
                    p.bind(r).unwrap();
                }
                reference.bind(r).unwrap();
            }
            let expected = reference.finish().unwrap();
            for p in provers {
                assert_eq!(p.finish().unwrap(), expected);
            }
        }
    }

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

    #[test]
    fn fused_storage_switches_at_first_binding_and_retains_capacity() {
        let bits = Mle::from_evaluations(vec![F2::ONE; 8]).unwrap();
        let columns = [Table::Bit(&bits)];
        let circuit = Circuit::new(1, vec![Gate::Input(0)], 0).unwrap();
        let options = crate::Options {
            fuse: true,
            ..Default::default()
        };
        let mut p = Prover::with_options(&circuit, 3, &columns, options, None).unwrap();
        let mut first_buffer = None;
        for (i, r) in [Q::ZERO, Q::ONE, Q::new(Binary64::ONE, Binary64::ONE)]
            .into_iter()
            .enumerate()
        {
            p.round_polynomial().unwrap();
            assert_eq!(matches!(&p.tables, Tables::Initial(_)), i == 0);
            p.bind(r).unwrap();
            let Tables::Fused(working) = &p.tables else {
                panic!()
            };
            assert_eq!(working.len(), 1);
            let v = &working[0];
            assert_eq!(v.len(), 4 >> i);
            assert_eq!(
                *first_buffer.get_or_insert((v.as_ptr(), v.capacity())),
                (v.as_ptr(), v.capacity())
            );
        }
        assert_eq!(p.finish().unwrap(), [Q::ONE]);
    }

    #[test]
    fn fused_constant_at_maximum_dimension_never_needs_a_claim_copy() {
        let n = usize::BITS as usize - 1;
        let y = Q::new(Binary64::ZERO, Binary64::ONE);
        let c = Circuit::new(0, vec![Gate::Constant(y)], 0).unwrap();
        let options = crate::Options {
            fuse: true,
            ..Default::default()
        };
        let mut p = Prover::with_options(&c, n, &[], options, None).unwrap();
        // Empty columns cancel in constant time at every nonterminal suffix count.
        for remaining in (1..=n).rev() {
            assert_eq!(p.bind(Q::ZERO), Err(Error::MissingRound));
            let g = p.round_polynomial().unwrap();
            if remaining == 1 {
                assert_eq!(g.coefficients(), &[y]);
            } else {
                assert!(g.coefficients().is_empty());
            }
            assert!(matches!(p.pending, Pending::Sent));
            p.bind(y).unwrap();
        }
        assert!(p.finish().unwrap().is_empty());
    }
}
