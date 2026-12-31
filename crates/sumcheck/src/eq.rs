//! Sumcheck for a product of two tables and a structured equality factor.

use alloc::{vec, vec::Vec};

use kyet_field::{Field, Quadratic128 as Q};
use kyet_polynomial::{
    MultilinearEvaluationPolynomial as Mle, MultilinearPoly, equality_hypercube,
};

use crate::{Error, RoundPolynomial, cube_size};

/// How to obtain Boolean suffix weights for [`EqualityProver`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EqualityMode {
    /// Store two weight tables for the low and high halves of the point.
    ///
    /// Holds `2^ceil(n/2) + 2^floor(n/2)` field elements including spare
    /// entries retained after binding.
    Split,
    /// Traverse the binary weight tree once per scan without division.
    ///
    /// Uses at most one temporary field element per remaining variable.
    Stream,
}

/// Proves the sum of `A(x) B(x) eq(z, x)` without materializing the full equality column.
///
/// Use [`crate::Verifier`] with the circuit `A * B * eq` in that input order
/// and degree bound three. Fix the point `z` before starting. After the last
/// challenge, check the two independent openings and [`kyet_polynomial::evaluate_equality`]
/// at the verifier's point. The prover alone cannot authenticate its outputs.
pub struct EqualityProver<'a> {
    originals: [&'a Mle<Q>; 2],
    working: Option<[Mle<Q>; 2]>,
    point: &'a [Q],
    prefix: Q,
    weights: Weights,
    cached: Option<RoundPolynomial<Q>>,
    pending: bool,
}

impl<'a> EqualityProver<'a> {
    /// Borrows both input tables and the equality point in low-bit-first order.
    ///
    /// Rejects dimensions that do not match or are not representable. Split
    /// mode builds the two [`EqualityMode::Split`] tables immediately. Stream
    /// mode allocates nothing until a scan or binding. Empty points are valid.
    pub fn new(
        a: &'a Mle<Q>,
        b: &'a Mle<Q>,
        z: &'a [Q],
        mode: EqualityMode,
    ) -> Result<Self, Error> {
        cube_size(z.len())?;
        if a.num_vars() != z.len() || b.num_vars() != z.len() {
            return Err(Error::Dimension);
        }
        let weights = match mode {
            EqualityMode::Split => {
                let (low, high) = z.split_at(z.len().div_ceil(2));
                Weights::Split {
                    low: equality_hypercube(low).ok_or(Error::ResourceLimit)?,
                    high: equality_hypercube(high).ok_or(Error::ResourceLimit)?,
                }
            }
            EqualityMode::Stream => Weights::Stream,
        };
        Ok(Self {
            originals: [a, b],
            working: None,
            point: z,
            prefix: Q::ONE,
            weights,
            cached: None,
            pending: false,
        })
    }

    /// Computes the Boolean sum and prepares the first cubic in a single pair scan.
    ///
    /// Uses the inputs, checks and weight storage of [`Self::new`]. For a
    /// nonempty point, holds up to four coefficients until the first call to
    /// [`Self::round_polynomial`]. Calling [`Self::bind`] before delivery
    /// still fails. An empty point returns the product of the two constants
    /// and a complete prover. The verifier still needs the agreed statement.
    pub fn prepare(
        a: &'a Mle<Q>,
        b: &'a Mle<Q>,
        z: &'a [Q],
        mode: EqualityMode,
    ) -> Result<(Q, Self), Error> {
        let mut prover = Self::new(a, b, z, mode)?;
        let sum = if z.is_empty() {
            a.evaluations()[0] * b.evaluations()[0]
        } else {
            let first = prover.message(z[0]);
            // The constant cancels between g(0) and g(1) in characteristic two.
            let sum = first
                .coefficients()
                .iter()
                .skip(1)
                .fold(Q::ZERO, |s, &x| s + x);
            prover.cached = Some(first);
            sum
        };
        Ok((sum, prover))
    }

    fn columns(&self) -> [&[Q]; 2] {
        let [a, b] = self
            .working
            .as_ref()
            .map(|[a, b]| [a, b])
            .unwrap_or(self.originals);
        [a.evaluations(), b.evaluations()]
    }

    /// Computes the Boolean sum after the challenges bound so far.
    ///
    /// Before the first binding this is the initial claim. Reads both tables
    /// once, using the scratch indicated by [`EqualityMode`]. Sending a
    /// polynomial does not change the sum until its challenge is bound.
    pub fn sum(&self) -> Q {
        let [a, b] = self.columns();
        let mut rows = a.iter().zip(b);
        let [sum] = self.weights.reduce::<1, false>(self.point, |w| {
            let (&x, &y) = rows.next().expect("one row per vertex");
            [w * x * y]
        });
        self.prefix * sum
    }

    /// Returns the next full cubic in ascending order, with high zeros removed.
    ///
    /// Delivers a prepared message if available. Otherwise scans adjacent
    /// pairs once and allocates up to four output coefficients plus
    /// [`EqualityMode`] scratch. Rejects duplicate or extra messages.
    pub fn round_polynomial(&mut self) -> Result<RoundPolynomial<Q>, Error> {
        let Some(&z) = self.point.first() else {
            return Err(Error::Finished);
        };
        if self.pending {
            return Err(Error::PendingRound);
        }
        self.pending = true;
        Ok(self.cached.take().unwrap_or_else(|| self.message(z)))
    }

    fn message(&self, z: Q) -> RoundPolynomial<Q> {
        if self.prefix.is_zero() {
            return RoundPolynomial::zero();
        }
        let [a, b] = self.columns();
        let mut pairs = a.as_chunks::<2>().0.iter().zip(b.as_chunks::<2>().0);
        // Weight one affine factor before forming the product at 0, 1
        // and its leading coefficient. This costs five products per pair.
        let [zero, one, leading] = self.weights.reduce::<3, true>(self.point, |w| {
            let (&[a0, a1], &[b0, b1]) = pairs.next().expect("one pair per suffix");
            let (x, y) = (w * a0, w * a1);
            [x * b0, y * b1, (x + y) * (b0 + b1)]
        });
        let [p0, p1, p2] = [zero, zero + one + leading, leading].map(|x| self.prefix * x);
        // In characteristic two eq(z, X) = (1 + z) + X.
        let c = Q::ONE + z;
        RoundPolynomial::from_coefficients(vec![c * p0, p0 + c * p1, p1 + c * p2, p2])
    }

    /// Binds the next low coordinate after sending its polynomial.
    ///
    /// Rejects a missing message or an extra challenge. The first call
    /// allocates two half-length working tables. Later calls fold in place
    /// and retain capacity. A zero equality prefix still folds both tables.
    pub fn bind(&mut self, r: Q) -> Result<(), Error> {
        let Some((&z, rest)) = self.point.split_first() else {
            return Err(Error::Finished);
        };
        if !self.pending {
            return Err(Error::MissingRound);
        }
        if let Some(tables) = self.working.as_mut() {
            for table in tables {
                table.fold_in_place(r).expect("a coordinate remains");
            }
        } else {
            self.working = Some(
                self.originals
                    .map(|t| t.fold(r).expect("a coordinate remains")),
            );
        }
        self.weights.remove_low_bit();
        self.prefix *= Q::ONE + z + r;
        self.point = rest;
        self.pending = false;
        Ok(())
    }

    /// Returns a new vector containing `[A(r), B(r), eq(z,r)]` in circuit order.
    ///
    /// Consumes the prover. Returns [`Error::Incomplete`] if any variable
    /// remains. With no variables equality is the empty product one.
    pub fn finish(self) -> Result<Vec<Q>, Error> {
        if !self.point.is_empty() {
            return Err(Error::Incomplete);
        }
        let [a, b] = self.columns();
        Ok(vec![a[0], b[0], self.prefix])
    }
}

enum Weights {
    Split { low: Vec<Q>, high: Vec<Q> },
    Stream,
}

impl Weights {
    /// Sum over a removed coordinate. Its challenge factor lives in the prefix.
    fn remove_low_bit(&mut self) {
        if let Self::Split { low, high } = self {
            let next = low.len() / 2;
            for i in 0..next {
                low[i] = low[2 * i] + low[2 * i + 1];
            }
            low.truncate(next);
            if next == 1 {
                core::mem::swap(low, high);
            }
        }
    }

    /// Visits vertices or adjacent pairs in order and sums D weighted values.
    /// Split mode multiplies each high weight only once per block and output.
    fn reduce<const D: usize, const PAIRS: bool>(
        &self,
        point: &[Q],
        mut term: impl FnMut(Q) -> [Q; D],
    ) -> [Q; D] {
        let mut total = [Q::ZERO; D];
        let mut add = |dest: &mut [Q; D], w| {
            for (slot, x) in dest.iter_mut().zip(term(w)) {
                *slot += x;
            }
        };
        match self {
            Self::Split { low, high } => {
                for &h in high {
                    let mut block = [Q::ZERO; D];
                    if PAIRS {
                        for &[x, y] in low.as_chunks::<2>().0 {
                            add(&mut block, x + y);
                        }
                    } else {
                        for &w in low {
                            add(&mut block, w);
                        }
                    }
                    for (slot, x) in total.iter_mut().zip(block) {
                        *slot += h * x;
                    }
                }
            }
            Self::Stream => {
                let suffix = &point[usize::from(PAIRS)..];
                stream(suffix, |w| add(&mut total, w));
            }
        }
        total
    }
}

/// Descend high bits first. Save each right sibling while emitting its left
/// subtree. Incrementing the vertex index enters the subtree at its lowest set bit.
pub(crate) fn stream(point: &[Q], mut visit: impl FnMut(Q)) {
    let mut right = vec![Q::ZERO; point.len()];
    for vertex in 0..1usize << point.len() {
        let (depth, mut weight) = if vertex == 0 {
            (point.len(), Q::ONE)
        } else {
            let bit = vertex.trailing_zeros() as usize;
            (bit, right[bit])
        };
        for j in (0..depth).rev() {
            right[j] = weight * point[j];
            weight += right[j];
        }
        visit(weight);
    }
}
