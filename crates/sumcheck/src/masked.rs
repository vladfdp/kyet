//! A cubic sumcheck prover that delays widening its Boolean factor.

use alloc::{vec, vec::Vec};

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{
    MultilinearEvaluationPolynomial as Mle, MultilinearPoly, UnivariatePoly, equality_hypercube,
};

use super::Pending;
use crate::{
    Circuit, Direct, Error, PackedBits, Prover, RoundPolynomial, Table, direct,
    packed_selector::subset_weights,
};

/// Number of low coordinates to bind before storing the folded Boolean factor.
///
/// Both choices stop at the available number of variables.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MaskDelay {
    /// Use masks of at most four bits, then expand each byte to one value.
    Three,
    /// Use masks of at most eight bits, then combine pairs of bytes.
    Four,
}

/// Proves the Boolean sum of the ordinary product of a bit, base and extension table.
///
/// Use the original three-input cubic and an independently agreed sum with
/// [`crate::Verifier`]. If the bit table is itself a sum of selectors, keep
/// the original verifier and recover each selector opening separately.
/// The masks index witness-dependent buckets and provide no hiding.
///
/// ```
/// use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
/// use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
/// use kyet_sumcheck::{Circuit, Error, MaskDelay, MaskedProver, Verifier};
///
/// # fn main() -> Result<(), Error> {
/// let bit = Mle::from_evaluations(vec![F2::ZERO, F2::ONE]).unwrap();
/// let base = Mle::from_evaluations(vec![B::ZERO, B::ONE]).unwrap();
/// let ext = Mle::from_evaluations(vec![Q::ZERO, Q::ONE]).unwrap();
/// let c = Circuit::from_products(3, &[(Q::ONE, &[0, 1, 2])])?;
/// let mut v = Verifier::new(&c, 1, Q::ONE)?;
/// let (sum, mut p) = MaskedProver::prepare(&bit, &base, &ext, MaskDelay::Three)?;
/// assert_eq!(sum, Q::ONE);
/// v.receive_round(p.round_polynomial()?)?;
/// let r = Q::new(B::ZERO, B::ONE); // Deterministic example only.
/// v.bind(r)?;
/// p.bind(r)?;
/// // Each public column is X, so the circuit evaluates to r³.
/// v.finish()?.check(&c, &[r; 3])?;
/// assert_eq!(p.finish()?, [r; 3]);
/// # Ok(()) }
/// ```
pub struct MaskedProver<'a> {
    circuit: Circuit<Q>,
    inputs: [Table<'a>; 3],
    packed: Option<PackedBits>,
    prefix: [Q; 4],
    delay: usize,
    remaining: usize,
    // [base, extension] until we insert the shortened selector at index zero.
    working: Vec<Mle<Q>>,
    claim: Q,
    cached: Option<RoundPolynomial<Q>>,
    pending: Pending,
    #[cfg(feature = "parallel")]
    workers: super::parallel::Workers,
}

impl<'a> MaskedProver<'a> {
    /// Computes the Boolean sum and caches the first full cubic for delivery.
    ///
    /// Rejects inconsistent dimensions with [`Error::Dimension`]. Uses the
    /// size checks of [`crate::Prover::direct`] and a fixed three-input circuit.
    /// For positive dimension, packs the bit table in a separate pass into
    /// `ceil(N/8)` bytes and retains at most four message coefficients.
    /// With zero variables returns the product at the only vertex and a
    /// complete prover. No challenge is allowed before a message is sent.
    pub fn prepare(
        bit: &'a Mle<F2>,
        base: &'a Mle<B>,
        extension: &'a Mle<Q>,
        delay: MaskDelay,
    ) -> Result<(Q, Self), Error> {
        Self::start(bit, base, extension, delay, None)
    }

    /// Prepares the same proof with scoped workers for message scans.
    ///
    /// Available with the `parallel` feature. The worker count, including
    /// the caller, must be 1 through 16 and `min_pairs` positive. Other
    /// settings return [`Error::ResourceLimit`]. Typed scans use the
    /// [`crate::Prover::with_direct_workers`] policy. Each mask range requires
    /// private buckets and three partial sums. Budget a stack for each
    /// extra worker. Packing, materialization and folds stay serial.
    #[cfg(feature = "parallel")]
    pub fn prepare_parallel(
        bit: &'a Mle<F2>,
        base: &'a Mle<B>,
        extension: &'a Mle<Q>,
        delay: MaskDelay,
        count: usize,
        min_pairs: usize,
    ) -> Result<(Q, Self), Error> {
        Self::start(bit, base, extension, delay, Some((count, min_pairs)))
    }

    fn start(
        bit: &'a Mle<F2>,
        base: &'a Mle<B>,
        extension: &'a Mle<Q>,
        delay: MaskDelay,
        _limits: Option<(usize, usize)>,
    ) -> Result<(Q, Self), Error> {
        let n = bit.num_vars();
        if base.num_vars() != n || extension.num_vars() != n {
            return Err(Error::Dimension);
        }
        let circuit = Circuit::from_products(3, &[(Q::ONE, &[0, 1, 2])])?;
        let inputs = [
            Table::Bit(bit),
            Table::Base(base),
            Table::Extension(extension),
        ];
        let first = Prover::direct(&circuit, n, &inputs, None, Direct::Simd)?;
        #[cfg(feature = "parallel")]
        let first = match _limits {
            Some((count, min_pairs)) => first.with_direct_workers(count, min_pairs)?,
            None => first,
        };
        let (claim, first) = first.prepare_first()?;
        let delay = match delay {
            MaskDelay::Three => 3,
            MaskDelay::Four => 4,
        };
        let prover = Self {
            cached: first.cached,
            #[cfg(feature = "parallel")]
            workers: first.workers,
            circuit,
            inputs,
            packed: (n != 0).then(|| PackedBits::pack(bit)),
            prefix: [Q::ZERO; 4],
            delay: n.min(delay),
            remaining: n,
            working: Vec::new(),
            claim,
            pending: Pending::Ready,
        };
        Ok((claim, prover))
    }

    /// Returns the next normalized polynomial in ascending coefficient order.
    ///
    /// Retains a copy until binding except on the final round. Mask scans
    /// share at most eight heap-allocated equality weights. Each active range uses
    /// up to 256 triples of extension scalars on its own stack. No suffix
    /// loop allocates. Returns [`Error::PendingRound`] for duplicate
    /// delivery, [`Error::Finished`] after the last bind or
    /// [`Error::ResourceLimit`] if equality weights cannot be reserved.
    pub fn round_polynomial(&mut self) -> Result<RoundPolynomial<Q>, Error> {
        if self.remaining == 0 {
            return Err(Error::Finished);
        }
        if !matches!(self.pending, Pending::Ready) {
            return Err(Error::PendingRound);
        }
        let g = if let Some(first) = self.cached.take() {
            first
        } else if let Some(bits) = &self.packed {
            let bound = bits.num_vars() - self.remaining;
            let weights = equality_hypercube(&self.prefix[..bound]).ok_or(Error::ResourceLimit)?;
            let [c0, c2, c3] = match bound {
                1 => self.bucket_sum::<4>(bits.bytes(), &weights),
                2 => self.bucket_sum::<16>(bits.bytes(), &weights),
                3 => self.bucket_sum::<256>(bits.bytes(), &weights),
                _ => unreachable!("only one to three coordinates use masks"),
            };
            // Only the aggregate cubic has the verifier's endpoint sum.
            RoundPolynomial::from_coefficients(vec![c0, self.claim + c2 + c3, c2, c3])
        } else {
            let scan = direct::Scan {
                method: Direct::Simd,
                #[cfg(feature = "parallel")]
                workers: self.workers.direct_count(1 << self.remaining, Direct::Simd),
            };
            direct::uniform(&self.circuit, &self.working, Some(self.claim), scan)
                .expect("three extension factors")
        };
        self.pending = if self.remaining > 1 {
            Pending::Track(g.clone())
        } else {
            Pending::Sent
        };
        Ok(g)
    }

    // Each endpoint represents 2, 4 or 8 low-bit vertices in one byte.
    // XOR of its two masks gives the selector slope by linearity over F2.
    fn bucket_sum<const K: usize>(&self, bytes: &[u8], weights: &[Q]) -> [Q; 3] {
        let width = K.ilog2() as usize;
        let mask = |i: usize| {
            let start = i * width;
            usize::from(bytes[start / 8] >> (start % 8)) & (K - 1)
        };
        let left = self.working[0].evaluations().as_chunks::<2>().0;
        let right = self.working[1].evaluations().as_chunks::<2>().0;
        let partial = |range: core::ops::Range<usize>| {
            let mut buckets = [[Q::ZERO; 3]; K];
            for i in range {
                let [a, b] = left[i];
                let [x, y] = right[i];
                let even = mask(2 * i);
                let delta = even ^ mask(2 * i + 1);
                let p0 = a * x;
                let p2 = (a + b) * (x + y);
                let p1 = p0 + p2 + b * y;
                buckets[even][0] += p0;
                buckets[even][1] += p2;
                buckets[delta][1] += p1;
                buckets[delta][2] += p2;
            }
            weighted_buckets(&mut buckets, weights)
        };
        #[cfg(feature = "parallel")]
        {
            // Each mask job consumes one pair at a time.
            let count = self.workers.direct_count(2 * left.len(), Direct::Scalar);
            if count > 1 {
                return super::reduce_blocks(count, left.len(), partial, |sum, part| {
                    for (dst, x) in sum.iter_mut().zip(part) {
                        *dst += x;
                    }
                });
            }
        }
        partial(0..left.len())
    }

    /// Binds the next low coordinate after delivering its message.
    ///
    /// The first bind creates two half-length extension columns. After
    /// `t = min(delay, n)` binds, a third column of `N/2^t` values
    /// temporarily overlaps packed bits and up to 512 lookup values.
    /// Later folds reuse all three allocations. Returns [`Error::MissingRound`]
    /// before delivery, [`Error::Finished`] after the last bind or
    /// [`Error::ResourceLimit`] if equality weights cannot be reserved.
    pub fn bind(&mut self, r: Q) -> Result<(), Error> {
        if self.remaining == 0 {
            return Err(Error::Finished);
        }
        if matches!(self.pending, Pending::Ready) {
            return Err(Error::MissingRound);
        }
        let mut selector = None;
        if let Some(bits) = &self.packed {
            let bound = bits.num_vars() - self.remaining;
            let mut prefix = self.prefix;
            prefix[bound] = r;
            if bound + 1 == self.delay {
                selector = Some(materialize(bits.bytes(), &prefix[..self.delay])?);
            }
            self.prefix = prefix;
        }
        if let Pending::Track(g) = &self.pending {
            self.claim = g.evaluate(r);
        }
        self.pending = Pending::Ready;
        if self.working.is_empty() {
            self.working = Vec::with_capacity(3);
            self.working.push(self.inputs[1].first_fold(r));
            self.working.push(self.inputs[2].first_fold(r));
        } else {
            for table in &mut self.working {
                table.fold_in_place(r).expect("a remaining variable");
            }
        }
        if let Some(selector) = selector {
            self.working.insert(0, selector);
            self.packed = None;
        }
        self.remaining -= 1;
        Ok(())
    }

    /// Returns the three openings in bit, base and extension order.
    ///
    /// Allocates a result vector. With zero variables, embeds the single
    /// entries directly. Returns [`Error::Incomplete`] before all bindings.
    /// Check the verifier's terminal value with independent openings.
    pub fn finish(self) -> Result<Vec<Q>, Error> {
        if self.remaining != 0 {
            return Err(Error::Incomplete);
        }
        Ok(if self.working.is_empty() {
            self.inputs.iter().map(|t| t.value(0)).collect()
        } else {
            self.working.iter().map(|t| t.evaluations()[0]).collect()
        })
    }
}

// A mask's weight is the sum of the weights of its set bits. At bit j
// the upper half gives its marginal. Fold that half into the lower half
// so later bits see both choices of j. Costs one product per bit and lane.
fn weighted_buckets<const LANES: usize>(buckets: &mut [[Q; LANES]], weights: &[Q]) -> [Q; LANES] {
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

// For one or two variables the sole byte has zero high padding.
// After four challenges combine two byte lookups instead of indexing 2^16 masks.
fn materialize(bytes: &[u8], point: &[Q]) -> Result<Mle<Q>, Error> {
    let mut low = subset_weights(&point[..point.len().min(3)])?;
    let values = if let Some(&r) = point.get(3) {
        let high: Vec<_> = low
            .iter_mut()
            .map(|w| {
                let t = *w * r;
                *w += t;
                t
            })
            .collect();
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[a, b]| low[usize::from(a)] + high[usize::from(b)])
            .collect()
    } else {
        bytes.iter().map(|&m| low[usize::from(m)]).collect()
    };
    Ok(Mle::from_evaluations(values).expect("one value per low-coordinate block"))
}
