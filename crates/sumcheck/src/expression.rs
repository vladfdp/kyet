use alloc::{vec, vec::Vec};
use kyet_field::BinaryField;

use crate::Error;

const MAX_INPUTS: usize = 65_536;
pub(crate) const MAX_GATES: usize = 65_536;
pub(crate) const MAX_DEGREE: usize = 1_024;
const MAX_COEFFICIENTS: usize = 1 << 20;

/// An arithmetic gate. Its position in the circuit is its zero-based ID.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Gate<F> {
    /// Reads an input table by its position in the public input order.
    Input(usize),
    /// Supplies a constant in the challenge field.
    Constant(F),
    /// Adds the outputs of two earlier gates.
    Add(usize, usize),
    /// Multiplies the outputs of two earlier gates as ordinary polynomials.
    Mul(usize, usize),
}

/// A validated arithmetic circuit over multilinear inputs.
///
/// Gate order is topological. Any number of gates may read a previous
/// result. Products preserve powers even when factors agree on the cube.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Circuit<F> {
    input_count: usize,
    gates: Vec<Gate<F>>,
    output: usize,
    degrees: Vec<usize>,
    offsets: Vec<usize>,
    // Store IDs only if the designated output leaves some gates unused.
    reachable: Option<alloc::boxed::Box<[usize]>>,
}

impl<F: BinaryField> Circuit<F> {
    /// Validates all gates and selects the gate at `output` as the result.
    ///
    /// Rejects missing inputs, forward or absent gate IDs, and missing outputs.
    /// The limits are 65,536 inputs, 65,536 gates, individual degree 1,024
    /// and 1,048,576 total gate coefficients (degree plus one per gate).
    /// These limits include unreachable gates. Allocates two metadata vectors
    /// with a total of `2 * gates.len() + 1` machine words. If any gates
    /// are unreachable, also stores one index per reachable gate.
    pub fn new(input_count: usize, gates: Vec<Gate<F>>, output: usize) -> Result<Self, Error> {
        if input_count > MAX_INPUTS || gates.len() > MAX_GATES {
            return Err(Error::ResourceLimit);
        }
        if output >= gates.len() {
            return Err(Error::InvalidGate);
        }
        let mut degrees: Vec<usize> = Vec::with_capacity(gates.len());
        let mut offsets = Vec::with_capacity(gates.len() + 1);
        let mut slots = 0usize;
        for (id, gate) in gates.iter().copied().enumerate() {
            let degree = match gate {
                Gate::Input(i) if i >= input_count => return Err(Error::InvalidInput),
                Gate::Input(_) => 1,
                Gate::Constant(_) => 0,
                Gate::Add(a, b) | Gate::Mul(a, b) if a >= id || b >= id => {
                    return Err(Error::InvalidGate);
                }
                Gate::Add(a, b) => degrees[a].max(degrees[b]),
                Gate::Mul(a, b) => degrees[a]
                    .checked_add(degrees[b])
                    .ok_or(Error::ResourceLimit)?,
            };
            if degree > MAX_DEGREE {
                return Err(Error::ResourceLimit);
            }
            degrees.push(degree);
            offsets.push(0usize);
            slots = slots.checked_add(degree + 1).ok_or(Error::ResourceLimit)?;
            if slots > MAX_COEFFICIENTS {
                return Err(Error::ResourceLimit);
            }
        }
        // The metadata buffer doubles as a bitmap before offsets are assigned.
        // Children precede their parents, so a descending walk reaches every
        // live gate exactly once, even with repeated or shared operands.
        offsets[output] = 1;
        for i in (0..=output).rev() {
            if offsets[i] != 0
                && let Gate::Add(a, b) | Gate::Mul(a, b) = gates[i]
            {
                offsets[a] = 1;
                offsets[b] = 1;
            }
        }
        let reachable = offsets.contains(&0).then(|| {
            let count = offsets.iter().sum();
            let mut ids = Vec::with_capacity(count);
            ids.extend((0..=output).filter(|&i| offsets[i] != 0));
            ids.into_boxed_slice()
        });
        let mut start = 0;
        for (offset, degree) in offsets.iter_mut().zip(&degrees) {
            *offset = start;
            start += degree + 1;
        }
        offsets.push(slots);
        Ok(Self {
            input_count,
            gates,
            output,
            degrees,
            offsets,
            reachable,
        })
    }

    /// Builds a weighted sum of products of zero-based input IDs.
    ///
    /// An empty sum is zero and an empty product is one. Repeated IDs
    /// retain multiplicity. Even zero-weight terms must have valid IDs.
    /// Uses the limits and metadata of [`Self::new`], a growing gate vector
    /// and a temporary lookup table of `input_count` machine words.
    ///
    /// ```
    /// use kyet_field::{Field, Quadratic128 as Q};
    /// use kyet_sumcheck::Circuit;
    ///
    /// // A²B + B
    /// let c = Circuit::from_products(2, &[(Q::ONE, &[0, 0, 1]), (Q::ONE, &[1])]).unwrap();
    /// assert_eq!(c.degree_bound(), 3);
    /// assert_eq!(c.evaluate(&[Q::ONE, Q::ONE]).unwrap(), Q::ZERO);
    /// ```
    pub fn from_products(input_count: usize, terms: &[(F, &[usize])]) -> Result<Self, Error> {
        if input_count > MAX_INPUTS || terms.len() > MAX_GATES {
            return Err(Error::ResourceLimit);
        }
        let mut gates = Vec::new();
        let mut inputs = vec![usize::MAX; input_count];
        let mut append = |gate| {
            let id = gates.len();
            if id == MAX_GATES {
                return Err(Error::ResourceLimit);
            }
            gates.push(gate);
            Ok(id)
        };
        let mut sum = None;
        for &(weight, factors) in terms {
            if factors.len() > MAX_DEGREE {
                return Err(Error::ResourceLimit);
            }
            let mut product = None;
            for &i in factors {
                let id = inputs.get_mut(i).ok_or(Error::InvalidInput)?;
                if *id == usize::MAX {
                    *id = append(Gate::Input(i))?;
                }
                product = Some(match product {
                    None => *id,
                    Some(left) => append(Gate::Mul(left, *id))?,
                });
            }
            let term = match product {
                None => append(Gate::Constant(weight))?,
                Some(id) if weight.is_one() => id,
                Some(id) => {
                    let scale = append(Gate::Constant(weight))?;
                    append(Gate::Mul(scale, id))?
                }
            };
            sum = Some(match sum {
                None => term,
                Some(left) => append(Gate::Add(left, term))?,
            });
        }
        let output = match sum {
            Some(id) => id,
            None => append(Gate::Constant(F::ZERO))?,
        };
        Self::new(input_count, gates, output)
    }

    /// Returns the required number of inputs, including unused positions.
    pub fn input_count(&self) -> usize {
        self.input_count
    }

    /// Borrows all gates in evaluation order.
    pub fn gates(&self) -> &[Gate<F>] {
        &self.gates
    }

    /// Returns the output gate ID.
    pub fn output(&self) -> usize {
        self.output
    }

    /// Returns an upper bound on the degree in each individual variable.
    ///
    /// Inputs have degree one and constants degree zero. Addition takes
    /// the maximum and multiplication the sum, ignoring cancellation.
    pub fn degree_bound(&self) -> usize {
        self.degrees[self.output]
    }

    /// Evaluates the circuit on one scalar per input in public order.
    ///
    /// Rejects a mismatched input count. Allocates one scalar per gate.
    pub fn evaluate(&self, inputs: &[F]) -> Result<F, Error> {
        if inputs.len() != self.input_count {
            return Err(Error::InputCount);
        }
        Ok(self.evaluate_into(inputs, &mut vec![F::ZERO; self.gates.len()]))
    }

    pub(crate) fn evaluate_into(&self, inputs: &[F], scratch: &mut [F]) -> F {
        let mut evaluate = |id: usize| {
            scratch[id] = match self.gates[id] {
                Gate::Input(i) => inputs[i],
                Gate::Constant(value) => value,
                Gate::Add(a, b) => scratch[a] + scratch[b],
                Gate::Mul(a, b) => scratch[a] * scratch[b],
            };
        };
        match &self.reachable {
            Some(ids) => ids.iter().copied().for_each(&mut evaluate),
            None => (0..self.gates.len()).for_each(evaluate),
        }
        scratch[self.output]
    }

    pub(crate) fn has_unused_gates(&self) -> bool {
        self.reachable.is_some()
    }

    pub(crate) fn degrees(&self) -> &[usize] {
        &self.degrees
    }

    pub(crate) fn offsets(&self) -> &[usize] {
        &self.offsets
    }
}

#[cfg(test)]
mod tests {
    use super::{Circuit, Error, Gate::*};
    use alloc::vec;
    use kyet_field::{Field, Tower2 as F};

    #[test]
    fn checks_all_ids_even_when_unused() {
        let new = Circuit::<F>::new;
        assert_eq!(new(0, vec![], 0), Err(Error::InvalidGate));
        assert_eq!(new(1, vec![Input(0)], 1), Err(Error::InvalidGate));
        assert_eq!(
            new(1, vec![Input(0), Input(1)], 0),
            Err(Error::InvalidInput)
        );
        for gate in [Mul(1, 0), Add(0, usize::MAX)] {
            assert_eq!(new(1, vec![Input(0), gate], 0), Err(Error::InvalidGate));
        }
        assert_eq!(
            Circuit::from_products(1, &[(F::ZERO, &[1])]),
            Err(Error::InvalidInput)
        );
    }

    #[test]
    fn limits_degree_and_total_scratch_independently() {
        let mut gates = vec![Input(0)];
        gates.extend((0..10).map(|i| Mul(i, i)));
        let new = Circuit::<F>::new;
        assert_eq!(new(1, gates.clone(), 10).unwrap().degree_bound(), 1024);
        gates.push(Mul(10, 10));
        assert_eq!(new(1, gates.clone(), 0), Err(Error::ResourceLimit));
        gates.pop();
        gates.extend(core::iter::repeat_n(Add(10, 0), 1024));
        assert_eq!(new(1, gates, 0), Err(Error::ResourceLimit));
        assert_eq!(
            Circuit::<F>::from_products(usize::MAX, &[]),
            Err(Error::ResourceLimit)
        );
    }

    #[test]
    fn indexed_terms_match_direct_evaluation() {
        let t = F::from_bits(2).unwrap();
        let c = Circuit::from_products(
            3,
            &[
                (t, &[0, 1]),
                (t + F::ONE, &[0, 0, 2]),
                (F::ONE, &[2]),
                (t, &[]),
            ],
        )
        .unwrap();
        assert_eq!(c.degree_bound(), 3);
        assert_eq!(c.evaluate(&[t]), Err(Error::InputCount));
        let elements = [F::ZERO, F::ONE, t, t + F::ONE];
        for a in elements {
            for b in elements {
                for z in elements {
                    let expected = t * a * b + (t + F::ONE) * a * a * z + z + t;
                    assert_eq!(c.evaluate(&[a, b, z]), Ok(expected));
                }
            }
        }
        assert_eq!(
            Circuit::<F>::from_products(0, &[]).unwrap().evaluate(&[]),
            Ok(F::ZERO)
        );
    }
}
