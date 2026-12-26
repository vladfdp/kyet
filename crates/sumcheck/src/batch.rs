//! Random linear combinations of fixed claims on a common Boolean cube.

#[path = "dots.rs"]
mod dots;
use alloc::vec::Vec;
pub use dots::{ProductBatch, ProductProver};
use kyet_field::{Field, Quadratic128 as Q};

use crate::{
    Circuit, Error, EvaluationClaim, Gate, Prover, Table, Verifier, cube_size,
    expression::MAX_GATES,
};

/// An ordered list of claimed sums of gates in a single public circuit.
///
/// All claims use the same number of variables, low-bit-first order and
/// ordered tables. Share a table by reusing its input ID. Use distinct IDs
/// for independent columns. A claim names a gate, even if it is unreachable
/// from the original output.
///
/// Fix the circuit, ordered inputs and all claims before the verifier samples
/// independent uniform weights in the challenge field. The caller must enforce
/// this order and bind the inputs. A known or all-zero weight vector can hide
/// incorrect claims. This reduction supplies neither commitments nor hiding.
#[derive(Debug)]
pub struct Batch<'a> {
    circuit: &'a Circuit<Q>,
    num_vars: usize,
    claims: &'a [(usize, Q)],
}

impl<'a> Batch<'a> {
    /// Borrows a nonempty list of (gate ID, Boolean sum) pairs without allocation.
    ///
    /// Repeated outputs are allowed. Returns [`Error::InputCount`] for an empty
    /// list, [`Error::InvalidGate`] for an unknown output and [`Error::ResourceLimit`]
    /// for more than 65,536 claims or an unrepresentable cube size.
    pub fn new(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        claims: &'a [(usize, Q)],
    ) -> Result<Self, Error> {
        cube_size(num_vars)?;
        if claims.is_empty() {
            return Err(Error::InputCount);
        }
        if claims.len() > MAX_GATES {
            return Err(Error::ResourceLimit);
        }
        if claims.iter().any(|&(id, _)| id >= circuit.gates().len()) {
            return Err(Error::InvalidGate);
        }
        Ok(Self {
            circuit,
            num_vars,
            claims,
        })
    }

    /// Builds a single weighted circuit and the corresponding weighted sum.
    ///
    /// Supply one independently sampled verifier weight per fixed claim, in
    /// order. The degree bound is the maximum across the selected outputs,
    /// even if some terms cancel. The new circuit keeps the original gates
    /// and adds three gates per claim minus one. Returns [`Error::InputCount`]
    /// for a weight count mismatch or [`Error::ResourceLimit`] if the combined
    /// circuit exceeds the limits in [`Circuit::new`].
    ///
    /// ```
    /// use kyet_field::{Binary64 as B, Field, Quadratic128 as Q};
    /// use kyet_sumcheck::{Batch, Circuit, Error, Gate::*};
    ///
    /// let c = Circuit::new(2, vec![Input(0), Input(1), Mul(0, 1)], 2)?;
    /// let claims = [(0, Q::ONE), (2, Q::ZERO)];
    /// let batch = Batch::new(&c, 1, &claims)?;
    /// // Deterministic weights only for this example.
    /// let combined = batch.combine(&[Q::ONE, Q::new(B::ZERO, B::ONE)])?;
    /// assert_eq!(combined.claim(), Q::ONE);
    /// assert_eq!(combined.circuit().degree_bound(), 2);
    /// # Ok::<(), Error>(())
    /// ```
    pub fn combine(&self, weights: &[Q]) -> Result<CombinedBatch, Error> {
        self.build(weights, None)
    }

    /// Factors a common input out of a sum of two-input products.
    ///
    /// For outputs `A Bᵢ`, build `A (Σ wᵢ Bᵢ)` with one gate for the shared
    /// input and four more gates per claim. Input order, repeated factors
    /// and the terminal obligation are preserved. Other shapes and factorizations exceeding the gate limit fall back to
    /// [`Self::combine`], with the same weight requirements and errors.
    pub fn combine_factored(&self, weights: &[Q]) -> Result<CombinedBatch, Error> {
        let factor = self.factors(self.claims[0].0).and_then(|pair| {
            pair.into_iter().find(|&a| {
                self.claims
                    .iter()
                    .all(|&(id, _)| self.factors(id).is_some_and(|p| p.contains(&a)))
            })
        });
        // A factored graph may be larger when many claims reuse one gate.
        let factor = factor.filter(|_| 4 * self.claims.len() < MAX_GATES);
        self.build(weights, factor)
    }

    // Match input IDs rather than gate IDs, including swapped operands and squares.
    fn factors(&self, id: usize) -> Option<[usize; 2]> {
        let gates = self.circuit.gates();
        let Gate::Mul(a, b) = gates[id] else {
            return None;
        };
        match (gates[a], gates[b]) {
            (Gate::Input(x), Gate::Input(y)) => Some([x, y]),
            _ => None,
        }
    }

    fn build(&self, weights: &[Q], factor: Option<usize>) -> Result<CombinedBatch, Error> {
        if self.claims.len() != weights.len() {
            return Err(Error::InputCount);
        }
        let count = if factor.is_some() {
            1 + 4 * weights.len()
        } else {
            self.circuit.gates().len() + 3 * weights.len() - 1
        };
        if count > MAX_GATES {
            return Err(Error::ResourceLimit);
        }
        let mut gates = Vec::with_capacity(count);
        if let Some(a) = factor {
            gates.push(Gate::Input(a));
        } else {
            gates.extend_from_slice(self.circuit.gates());
        }
        let mut claim = Q::ZERO;
        let mut output = None;
        for (&(id, sum), &weight) in self.claims.iter().zip(weights) {
            claim += weight * sum;
            let source = if let Some(a) = factor {
                let [x, y] = self.factors(id).expect("all outputs share an input");
                gates.push(Gate::Input(if x == a { y } else { x }));
                gates.len() - 1
            } else {
                id
            };
            let scale = gates.len();
            gates.push(Gate::Constant(weight));
            gates.push(Gate::Mul(scale, source));
            if let Some(previous) = output {
                gates.push(Gate::Add(previous, scale + 1));
            }
            output = Some(gates.len() - 1);
        }
        if factor.is_some() {
            gates.push(Gate::Mul(0, gates.len() - 1));
        }
        let root = gates.len() - 1;
        let circuit = Circuit::new(self.circuit.input_count(), gates, root)?;
        Ok(CombinedBatch {
            circuit,
            num_vars: self.num_vars,
            claim,
        })
    }
}

/// A weighted sumcheck statement for one common point.
///
/// The prover and verifier must derive this same circuit and sum from the
/// fixed batch and verifier weights. Sample a fresh independent challenge
/// after accepting each round, following [`Verifier`]. Folding is shared
/// across all uses of each input ID.
#[derive(Debug)]
pub struct CombinedBatch {
    circuit: Circuit<Q>,
    num_vars: usize,
    claim: Q,
}

impl CombinedBatch {
    /// Returns the weighted circuit with its derived individual degree bound.
    pub fn circuit(&self) -> &Circuit<Q> {
        &self.circuit
    }

    /// Returns the weighted Boolean sum used by both parties.
    pub fn claim(&self) -> Q {
        self.claim
    }

    /// Starts a prover over all ordered batch inputs with the known sum.
    ///
    /// Uses the dimension and allocation checks of [`Prover::with_claim`].
    pub fn prover<'a>(&'a self, tables: &'a [Table<'a>]) -> Result<Prover<'a>, Error> {
        Prover::with_claim(&self.circuit, self.num_vars, tables, self.claim)
    }

    /// Starts the weighted verifier, reserving one scalar per variable.
    pub fn verifier(&self) -> Result<Verifier<Q>, Error> {
        Verifier::new(&self.circuit, self.num_vars, self.claim)
    }

    /// Checks the weighted terminal value against every ordered input opening.
    ///
    /// Use the result of this batch's [`Verifier::finish`]. Authenticate or
    /// independently evaluate every input at its point before calling this
    /// method. Returns [`Error::Dimension`] for a wrong point length or the
    /// errors of [`EvaluationClaim::check`]. Uses one scalar per combined gate.
    pub fn check(&self, terminal: &EvaluationClaim<Q>, openings: &[Q]) -> Result<(), Error> {
        if terminal.point.len() != self.num_vars {
            return Err(Error::Dimension);
        }
        terminal.check(&self.circuit, openings)
    }
}
