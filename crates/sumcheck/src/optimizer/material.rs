//! Replace selected affine subexpressions with their own multilinear columns.
//!
//! A gate of structural degree one contains only additions and products with
//! a constant side. Its value commutes with every MLE fold, including at a
//! non-Boolean challenge. Products of two variable operands stay in the circuit.

use alloc::{vec, vec::Vec};
use core::alloc::Layout;
use kyet_field::{Field, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;

use super::remap;
use crate::{Circuit, Error, Gate, Table, cube_size};
use Gate::{Add, Constant, Input, Mul};

const MAX_VALUES: usize = (64 << 20) / size_of::<Q>();
const LANES: usize = 8;

/// Compact residual circuit and a shared, topological program for new columns.
pub(super) struct Material {
    /// Input order is surviving originals followed by the new affine columns.
    pub(super) circuit: Circuit<Q>,
    sources: Vec<usize>,
    program: Vec<Gate<Q>>,
    outputs: Vec<usize>,
}

// Estimate one unit for a table read, write or addition, four for a Q
// multiplication. A new column needs two reads and a slope per suffix,
// an extra fold (two adds and one multiply), and one write per vertex.
const EXTRA_PAIR: u64 = 3 + 6;
const EXTRA_ROW: u64 = 1;

/// Returns (work saved per suffix, work spent per vertex) for an affine gate.
/// Give no credit for constant subgraphs, which another pass may have folded.
fn prices(c: &Circuit<Q>, id: usize) -> (u64, u64) {
    match c.gates()[id] {
        Input(_) => (3, 1),
        Constant(_) => (0, 0),
        Add(a, b) => ((c.degrees()[a] + c.degrees()[b]) as u64, 1),
        Mul(..) => (8 * c.degrees()[id] as u64, 4),
    }
}

/// Rank affine operands of nonlinear gates and the output. Apportion a
/// shared child's estimated savings across its live edges, including both
/// reads of a repeated operand. The final test prices the actual union.
fn select(c: &Circuit<Q>, limit: usize, cost: bool) -> Vec<bool> {
    let n = c.output() + 1;
    let mut uses = vec![0u64; n];
    let mut boundary = vec![false; n];
    uses[c.output()] = 1;
    boundary[c.output()] = true;
    for id in (0..n).rev() {
        if uses[id] != 0
            && let Add(a, b) | Mul(a, b) = c.gates()[id]
        {
            for child in [a, b] {
                uses[child] += 1;
                boundary[child] |= c.degrees()[id] > 1;
            }
        }
    }

    let mut candidates = Vec::new();
    let mut share = vec![0u64; n];
    for id in 0..n {
        if uses[id] == 0 || c.degrees()[id] != 1 {
            continue;
        }
        let (pair, row) = prices(c, id);
        let mut gain = pair - row;
        if let Add(a, b) | Mul(a, b) = c.gates()[id] {
            gain += share[a] + share[b];
            if boundary[id] && (!cost || gain > EXTRA_PAIR + EXTRA_ROW) {
                candidates.push((gain, uses[id], id));
            }
        }
        share[id] = gain / uses[id];
    }
    if candidates.len() > limit {
        candidates.select_nth_unstable_by(limit, |a, b| b.cmp(a));
        candidates.truncate(limit);
    }
    let mut cuts = vec![false; n];
    for (_, _, id) in candidates {
        cuts[id] = true;
    }
    cuts
}

/// Marks the two subgraphs. An operand shared with an uncut path may be
/// required by both, so charge its preparation without crediting its removal.
fn partition(c: &Circuit<Q>, cuts: &[bool]) -> (Vec<bool>, Vec<bool>) {
    let mut prepare = cuts.to_vec();
    let mut keep = vec![false; cuts.len()];
    keep[c.output()] = true;
    for id in (0..cuts.len()).rev() {
        if let Add(a, b) | Mul(a, b) = c.gates()[id] {
            for child in [a, b] {
                prepare[child] |= prepare[id];
                keep[child] |= keep[id] && !cuts[id];
            }
        }
    }
    (prepare, keep)
}

impl Material {
    /// Plans at most 64 MiB of new columns, with linear gate and input metadata.
    ///
    /// The cost filter first requires positive estimated savings per cut at
    /// large N. Then it prices N preparation rows and N−1 suffixes, counting
    /// shared work once. Every omitted original still needs N−1 folds at
    /// finish, so no saving is credited for dropping its working column.
    pub(super) fn new(c: &Circuit<Q>, n: usize, cost: bool) -> Result<Option<Self>, Error> {
        let len = cube_size(n)?;
        let limit = MAX_VALUES / len;
        if limit == 0 || n == 0 {
            return Ok(None);
        }
        let cuts = select(c, limit, cost);
        let count = cuts.iter().filter(|&&b| b).count();
        if count == 0 {
            return Ok(None);
        }
        let (prepare, keep) = partition(c, &cuts);
        let mut columns = vec![usize::MAX; c.input_count()];
        // Dense evaluation loads two endpoints per public ID, even for
        // unused inputs. Deduct each surviving pair only on its first use.
        let mut saved = 2 * c.input_count() as u64;
        let mut build = 0u64;
        for id in 0..cuts.len() {
            if keep[id]
                && let Input(i) = c.gates()[id]
                && columns[i] == usize::MAX
            {
                columns[i] = 0;
                saved -= 2;
            }
            if prepare[id] {
                let (pair, row) = prices(c, id);
                build += row;
                if !keep[id] || cuts[id] {
                    // Each removed input gate still saves its own slope.
                    saved += match c.gates()[id] {
                        Input(_) => 1,
                        _ => pair,
                    };
                }
            }
        }
        // len <= MAX_VALUES and at most 65,536 gates, so u64 suffices.
        let rows = len as u64;
        let extra = (rows - 1) * EXTRA_PAIR + rows * EXTRA_ROW;
        if cost && (rows - 1) * saved <= rows * build + count as u64 * extra {
            return Ok(None);
        }

        let mut sources = Vec::new();
        for (i, slot) in columns.iter_mut().enumerate() {
            if *slot != usize::MAX {
                *slot = sources.len();
                sources.push(i);
            }
        }
        let mut ids = vec![0; cuts.len()];
        let mut program = Vec::with_capacity(prepare.iter().filter(|&&b| b).count());
        let mut outputs = Vec::with_capacity(count);
        for id in 0..cuts.len() {
            if prepare[id] {
                ids[id] = program.len();
                program.push(remap(c.gates()[id], &ids));
                if cuts[id] {
                    outputs.push(ids[id]);
                }
            }
        }

        // Full-length forms fold in place. Preparation scratch is gone
        // before any surviving original allocates its half-length fold.
        let folds = (len / 2)
            .checked_mul(sources.len())
            .ok_or(Error::ResourceLimit)?;
        let peak = (len * count)
            .checked_add(folds.max(LANES * program.len()))
            .ok_or(Error::ResourceLimit)?;
        Layout::array::<Q>(peak).map_err(|_| Error::ResourceLimit)?;

        let mut gates = Vec::with_capacity(keep.iter().filter(|&&b| b).count());
        let mut inputs = sources.len();
        for id in 0..cuts.len() {
            if keep[id] {
                ids[id] = gates.len();
                gates.push(if cuts[id] {
                    inputs += 1;
                    Input(inputs - 1)
                } else if let Input(i) = c.gates()[id] {
                    Input(columns[i])
                } else {
                    remap(c.gates()[id], &ids)
                });
            }
        }
        let circuit = Circuit::new(inputs, gates, ids[c.output()])?;
        Ok(Some(Self {
            circuit,
            sources,
            program,
            outputs,
        }))
    }

    /// Returns surviving original IDs in increasing order.
    pub(super) fn sources(&self) -> &[usize] {
        &self.sources
    }

    /// Returns the number of new full-length extension columns.
    pub(super) fn count(&self) -> usize {
        self.outputs.len()
    }

    /// Evaluates only the new columns on validated inputs of the planned size.
    ///
    /// Reuses at most eight extension values per preparation gate across
    /// all rows. Tile width divides the power-of-two table length.
    pub(super) fn columns(&self, n: usize, inputs: &[Table<'_>]) -> Vec<Mle<Q>> {
        let len = 1 << n;
        if len < LANES {
            self.tiles::<1>(len, inputs)
        } else {
            self.tiles::<LANES>(len, inputs)
        }
    }

    fn tiles<const W: usize>(&self, len: usize, inputs: &[Table<'_>]) -> Vec<Mle<Q>> {
        let mut columns: Vec<_> = (0..self.count()).map(|_| Vec::with_capacity(len)).collect();
        let mut values = vec![[Q::ZERO; W]; self.program.len()];
        for row in (0..len).step_by(W) {
            for (id, gate) in self.program.iter().copied().enumerate() {
                values[id] = match gate {
                    Input(i) => core::array::from_fn(|j| inputs[i].value(row + j)),
                    Constant(x) => [x; W],
                    Add(a, b) => core::array::from_fn(|j| values[a][j] + values[b][j]),
                    Mul(a, b) => core::array::from_fn(|j| values[a][j] * values[b][j]),
                };
            }
            for (out, &id) in columns.iter_mut().zip(&self.outputs) {
                out.extend_from_slice(&values[id]);
            }
        }
        columns
            .into_iter()
            .map(|column| Mle::from_evaluations(column).expect("validated cube size"))
            .collect()
    }
}

#[cfg(test)]
#[path = "material_tests.rs"]
mod tests;
