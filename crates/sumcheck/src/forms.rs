//! Checked products of three sums of original multilinear inputs.

use alloc::{vec, vec::Vec};

use kyet_field::{Binary64 as B, ExtensionField, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly, UnivariatePoly};

use crate::{Circuit, Error, Gate, RoundPolynomial};

/// How [`FormProver`] evaluates its three linear forms.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FormMode {
    /// Build three base-field columns once. Fold only these sums and evaluate
    /// the originals separately at the final point.
    Materialize,
    /// Sum the two endpoints of each form separately for every suffix.
    /// Fold the original columns, which supply the final openings directly.
    Recompute,
}

/// Proves an agreed cubic circuit using three equivalent sums of input columns.
///
/// Each group lists the zero-based input IDs of one sum. A repeated ID
/// contributes once per occurrence. Groups may overlap and unused columns
/// still receive an opening. Keep the original circuit, input order and
/// independently checked terminal input evaluations for the verifier.
pub struct FormProver<'a> {
    originals: &'a [Mle<B>],
    forms: Option<[Mle<B>; 3]>,
    groups: Option<[&'a [usize]; 3]>,
    working: Option<Vec<Mle<Q>>>,
    point: Vec<Q>,
    sum: Option<Q>,
    cached: Option<RoundPolynomial<Q>>,
    pending: Option<RoundPolynomial<Q>>,
}

impl<'a> FormProver<'a> {
    /// Checks the ordinary cubic identity before preparing any table.
    ///
    /// The circuit must have degree bound three. Its output must equal
    /// the product of the three nonempty groups as a formal polynomial.
    /// A mismatch returns [`Error::Expression`]. Also rejects invalid IDs,
    /// counts or dimensions. A supplied initial sum must be correct.
    ///
    /// The check allocates metadata through the output gate and bounds the
    /// total expanded terms across reachable gates and the proposed product
    /// at 16,384 before cancellation. Excess work returns [`Error::ResourceLimit`].
    /// Reserves one challenge per variable. Materialization additionally
    /// allocates three base columns of the original length.
    pub fn new(
        circuit: &Circuit<Q>,
        columns: &'a [Mle<B>],
        groups: [&'a [usize]; 3],
        mode: FormMode,
        sum: Option<Q>,
    ) -> Result<Self, Error> {
        if columns.len() != circuit.input_count() {
            return Err(Error::InputCount);
        }
        let n = columns.first().ok_or(Error::InputCount)?.num_vars();
        if columns.iter().any(|t| t.num_vars() != n) {
            return Err(Error::Dimension);
        }
        let len = columns[0].evaluations().len();
        let working = match mode {
            FormMode::Materialize => 3,
            FormMode::Recompute => columns.len(),
        };
        let entries = len.checked_mul(working).ok_or(Error::ResourceLimit)?;
        // N base values per column occupy as many bytes as N/2 extension values.
        core::alloc::Layout::array::<B>(entries).map_err(|_| Error::ResourceLimit)?;
        check_identity(circuit, groups)?;
        let forms = (mode == FormMode::Materialize).then(|| {
            groups.map(|ids| {
                let mut values = columns[ids[0]].evaluations().to_vec();
                for &id in &ids[1..] {
                    for (dst, &x) in values.iter_mut().zip(columns[id].evaluations()) {
                        *dst += x;
                    }
                }
                Mle::from_evaluations(values).expect("same length as a validated column")
            })
        });
        Ok(Self {
            originals: columns,
            forms,
            groups: (mode == FormMode::Recompute).then_some(groups),
            working: None,
            point: Vec::with_capacity(n),
            sum,
            cached: None,
            pending: None,
        })
    }

    /// Computes the Boolean sum from the first cubic without a separate claim scan.
    ///
    /// Uses the inputs, checks and form storage of [`Self::new`]. After
    /// any materialization, visits each first-round suffix once and retains
    /// up to four coefficients until [`Self::round_polynomial`]. A challenge
    /// before delivery still fails. For zero variables evaluates the checked
    /// product once and returns a complete prover. The verifier still needs
    /// the agreed statement and original input openings.
    pub fn prepare(
        circuit: &Circuit<Q>,
        columns: &'a [Mle<B>],
        groups: [&'a [usize]; 3],
        mode: FormMode,
    ) -> Result<(Q, Self), Error> {
        let mut prover = Self::new(circuit, columns, groups, mode, None)?;
        let sum = if prover.complete() {
            let tables = prover.base_columns();
            let ids = prover.groups.unwrap_or([&[0], &[1], &[2]]);
            let [a, b, c] = ids.map(|group| {
                group
                    .iter()
                    .fold(B::ZERO, |s, &i| s + tables[i].evaluations()[0])
            });
            Q::embed(a * b * c)
        } else {
            let first = message(prover.base_columns(), prover.groups, None, Q::embed);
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

    fn complete(&self) -> bool {
        self.point.len() == self.originals[0].num_vars()
    }

    fn base_columns(&self) -> &[Mle<B>] {
        self.forms
            .as_ref()
            .map(|x| &x[..])
            .unwrap_or(self.originals)
    }

    /// Returns the next full polynomial, retaining a copy until binding.
    ///
    /// Uses constant scan scratch and up to four coefficients per copy.
    /// Returns an error after the last bind or for a duplicate message.
    pub fn round_polynomial(&mut self) -> Result<RoundPolynomial<Q>, Error> {
        if self.complete() {
            return Err(Error::Finished);
        }
        if self.pending.is_some() {
            return Err(Error::PendingRound);
        }
        let g = self.cached.take().unwrap_or_else(|| match &self.working {
            None => message(self.base_columns(), self.groups, self.sum, Q::embed),
            Some(columns) => message(columns, self.groups, self.sum, core::convert::identity),
        });
        self.pending = Some(g.clone());
        Ok(g)
    }

    /// Binds the next low coordinate after sending a message.
    ///
    /// The first binding allocates a half-length extension table per form
    /// or original column. Each materialized base form is dropped immediately
    /// after folding it, so at most four form tables coexist. Later folds
    /// retain their capacities. Rejects missing messages or extra challenges.
    pub fn bind(&mut self, r: Q) -> Result<(), Error> {
        if self.complete() {
            return Err(Error::Finished);
        }
        let g = self.pending.take().ok_or(Error::MissingRound)?;
        self.sum = Some(g.evaluate(r));
        self.point.push(r);
        match &mut self.working {
            None => {
                let fold = |t: &Mle<B>| t.fold_ext(r).expect("one or more variables remain");
                self.working = Some(match self.forms.take() {
                    Some(forms) => forms.into_iter().map(|t| fold(&t)).collect(),
                    None => self.originals.iter().map(fold).collect(),
                });
            }
            Some(columns) => {
                for column in columns {
                    column
                        .fold_in_place(r)
                        .expect("one or more variables remain");
                }
            }
        }
        Ok(())
    }

    /// Returns a new vector of original input evaluations in public input order.
    ///
    /// Returns [`Error::Incomplete`] before all coordinates are bound. After
    /// materialization, drops the folded forms before evaluating each original
    /// column with one half-length extension scratch table at a time.
    pub fn finish(self) -> Result<Vec<Q>, Error> {
        if !self.complete() {
            return Err(Error::Incomplete);
        }
        if self.groups.is_some()
            && let Some(columns) = &self.working
        {
            return Ok(columns.iter().map(|t| t.evaluations()[0]).collect());
        }
        drop(self.working);
        drop(self.forms);
        Ok(self
            .originals
            .iter()
            .map(|t| t.evaluate_ext(&self.point).expect("all variables bound"))
            .collect())
    }
}

/// Evaluate the same cubic kernel on materialized or freshly formed endpoints.
fn message<F: Field>(
    columns: &[Mle<F>],
    groups: Option<[&[usize]; 3]>,
    sum: Option<Q>,
    lift: impl Fn(F) -> Q,
) -> RoundPolynomial<Q> {
    let len = columns[0].evaluations().len();
    let pair = |id: usize, i: usize| {
        let v = columns[id].evaluations();
        [v[i], v[i + 1]]
    };
    let [c0, one, c2, c3] = match groups {
        Some(groups) => cubic(len, sum.is_none(), |i| {
            groups.map(|ids| {
                let mut out = pair(ids[0], i);
                for &id in &ids[1..] {
                    let [a, b] = pair(id, i);
                    out[0] += a;
                    out[1] += b;
                }
                out
            })
        }),
        None => cubic(len, sum.is_none(), |i| [pair(0, i), pair(1, i), pair(2, i)]),
    }
    .map(lift);
    let s = sum.unwrap_or(c0 + one);
    RoundPolynomial::from_coefficients(vec![c0, s + c2 + c3, c2, c3])
}

fn cubic<F: Field>(len: usize, need_one: bool, terms: impl Fn(usize) -> [[F; 2]; 3]) -> [F; 4] {
    let [mut zero, mut one, mut second, mut third] = [F::ZERO; 4];
    for i in (0..len).step_by(2) {
        let [[a, a1], [b, b1], [c, c1]] = terms(i);
        let p0 = a * b;
        let p2 = (a + a1) * (b + b1);
        let p_at_one = a1 * b1;
        let p1 = p_at_one + p0 + p2;
        zero += p0 * c;
        second += p2 * c + p1 * (c + c1);
        third += p2 * (c + c1);
        if need_one {
            one += p_at_one * c1;
        }
    }
    [zero, one, second, third]
}

// A sorted tuple keeps multiplicity. For example [i, i, j] represents X_i² X_j.
type Term = ([usize; 3], Q);
const EMPTY: usize = usize::MAX;
const TERM_LIMIT: usize = 16_384;

/// Compare formal expansions before any challenge is chosen. Every live
/// gate expands once. Charge its output even if some terms will later cancel.
fn check_identity(c: &Circuit<Q>, groups: [&[usize]; 3]) -> Result<(), Error> {
    if c.degree_bound() != 3 || groups.iter().any(|g| g.is_empty()) {
        return Err(Error::Expression);
    }
    let mut budget = TERM_LIMIT;
    let mut count = 1usize;
    for ids in groups {
        count = count
            .checked_mul(ids.len())
            .filter(|&n| n <= budget)
            .ok_or(Error::ResourceLimit)?;
        if ids.iter().any(|&i| i >= c.input_count()) {
            return Err(Error::InvalidInput);
        }
    }
    budget -= count;
    let mut live = vec![false; c.output() + 1];
    live[c.output()] = true;
    for i in (0..=c.output()).rev() {
        if live[i]
            && let Gate::Add(a, b) | Gate::Mul(a, b) = c.gates()[i]
        {
            live[a] = true;
            live[b] = true;
        }
    }

    let mut terms: Vec<Vec<Term>> = Vec::with_capacity(live.len());
    for (i, active) in live.into_iter().enumerate() {
        if !active {
            terms.push(Vec::new());
            continue;
        }
        let gate = c.gates()[i];
        let width = match gate {
            Gate::Constant(_) | Gate::Input(_) => 1,
            Gate::Add(a, b) => terms[a].len() + terms[b].len(),
            Gate::Mul(a, b) => terms[a]
                .len()
                .checked_mul(terms[b].len())
                .ok_or(Error::ResourceLimit)?,
        };
        budget = budget.checked_sub(width).ok_or(Error::ResourceLimit)?;
        let mut out = Vec::with_capacity(width);
        match gate {
            Gate::Input(k) => out.push(([k, EMPTY, EMPTY], Q::ONE)),
            Gate::Constant(k) => out.push(([EMPTY; 3], k)),
            Gate::Add(a, b) => {
                out.extend_from_slice(&terms[a]);
                out.extend_from_slice(&terms[b]);
            }
            Gate::Mul(a, b) => {
                for &(left, x) in &terms[a] {
                    for &(right, y) in &terms[b] {
                        let mut key = left;
                        let start = key.partition_point(|&j| j != EMPTY);
                        let len = right.partition_point(|&j| j != EMPTY);
                        // No reachable gate exceeds the root's degree bound of three.
                        key[start..start + len].copy_from_slice(&right[..len]);
                        key.sort_unstable();
                        out.push((key, x * y));
                    }
                }
            }
        }
        terms.push(out);
    }
    let mut difference = terms.pop().expect("a validated output");
    drop(terms);
    difference.reserve_exact(count);
    for &a in groups[0] {
        for &b in groups[1] {
            for &d in groups[2] {
                let mut key = [a, b, d];
                key.sort_unstable();
                difference.push((key, Q::ONE));
            }
        }
    }
    difference.sort_unstable_by_key(|&(key, _)| key);
    for same in difference.chunk_by(|x, y| x.0 == y.0) {
        if !same.iter().fold(Q::ZERO, |s, &(_, w)| s + w).is_zero() {
            return Err(Error::Expression);
        }
    }
    Ok(())
}
