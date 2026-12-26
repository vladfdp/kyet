#[path = "claim_fast.rs"]
mod fast;
pub use fast::direct_claim;

use crate::{Circuit, Error, Table, inputs};
use alloc::{vec, vec::Vec};
use kyet_field::{BinaryField, Field, Quadratic128};

/// The circuit must evaluate to `value` at `point`.
#[must_use = "check the terminal circuit value against independent or authenticated openings"]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaluationClaim<F> {
    /// Challenges in binding order, least significant variable first.
    pub point: Vec<F>,
    /// Final univariate evaluation, or the original sum for zero variables.
    pub value: F,
}

impl<F: BinaryField> EvaluationClaim<F> {
    /// Checks the agreed circuit on independent table evaluations at this point.
    ///
    /// Use the claim returned by the agreed verifier. Independently evaluate
    /// or authenticate every input at `self.point` in the original order.
    /// This method checks the scalar circuit relation only. It cannot verify
    /// the point, the origin of the values or the identity of the circuit.
    /// Uses one scalar per gate. Returns [`Error::InputCount`] for a wrong
    /// count and [`Error::Terminal`] for a different circuit value.
    pub fn check(&self, circuit: &Circuit<F>, values: &[F]) -> Result<(), Error> {
        if circuit.evaluate(values)? != self.value {
            return Err(Error::Terminal);
        }
        Ok(())
    }
}

/// Computes the Boolean sum with a single scan of the original tables.
///
/// Checks the input dimensions and count independently of dense folding capacity.
/// Embeds one row at a time and allocates one scalar per input and gate.
/// A zero-input circuit has the same value at every vertex.
pub fn initial_claim(
    circuit: &Circuit<Quadratic128>,
    num_vars: usize,
    tables: &[Table<'_>],
) -> Result<Quadratic128, Error> {
    let entries = inputs::validate_shape(circuit, num_vars, tables)?;
    scan(circuit, num_vars, tables, entries)
}

// The shape check is shared between the public entry points.
fn scan(
    circuit: &Circuit<Quadratic128>,
    num_vars: usize,
    tables: &[Table<'_>],
    entries: usize,
) -> Result<Quadratic128, Error> {
    if tables.is_empty() {
        return if num_vars == 0 {
            circuit.evaluate(&[])
        } else {
            Ok(Quadratic128::ZERO)
        };
    }
    let mut row = vec![Quadratic128::ZERO; tables.len()];
    let mut scratch = vec![Quadratic128::ZERO; circuit.gates().len()];
    let mut sum = Quadratic128::ZERO;
    for index in 0..entries {
        for (x, table) in row.iter_mut().zip(tables) {
            *x = table.value(index);
        }
        sum += circuit.evaluate_into(&row, &mut scratch);
    }
    Ok(sum)
}
