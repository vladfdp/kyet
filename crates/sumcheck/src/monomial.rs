//! Typed scans for unscaled monomials of four to sixteen factors.

use alloc::vec::Vec;
use kyet_field::{Binary64 as B, Binary64ProductSum as Sum, ExtensionField, Field};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;

use super::{Circuit, Error, Options, Prover, Q, RoundPolynomial, Strategy, Table, Tables};
use crate::{Gate, direct::Dot};

const MAX: usize = 16;

/// How to form an unscaled monomial's round polynomial.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Monomial {
    /// Multiply by one affine factor at a time, updating coefficients in place.
    Iterative,
    /// Form two nearly equal groups, then defer reduction of their convolution.
    Balanced,
}

impl<'a> Prover<'a> {
    /// Starts a prover for an unscaled product of four through sixteen input factors.
    ///
    /// The output may use any tree of multiplication gates, with repeated
    /// factors or shared intermediate products. A sum or constant in this
    /// tree, even multiplication by one, returns [`Error::InvalidGate`].
    /// The same error covers an unsupported factor count. All columns,
    /// including unused ones, must be uniformly [`Table::Base`] or uniformly
    /// [`Table::Extension`]. Other layouts return [`Error::InvalidInput`].
    ///
    /// Uses the dimension checks and folds of [`Self::new`]. A supplied
    /// sum must be correct, as for [`Self::with_claim`]. Without one the
    /// first scan computes every coefficient. Each scan is serial, uses
    /// bounded stack scratch and allocates up to 17 coefficients for the
    /// message and a pending copy. Workers can parallelize separate folds.
    pub fn monomial(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
        sum: Option<Q>,
        mode: Monomial,
    ) -> Result<Self, Error> {
        let mut p = Self::with_options(circuit, num_vars, tables, Options::default(), sum)?;
        factors(circuit)?;
        if !tables.iter().all(|t| matches!(t, Table::Base(_)))
            && !tables.iter().all(|t| matches!(t, Table::Extension(_)))
        {
            return Err(Error::InvalidInput);
        }
        p.strategy = Strategy::Monomial(mode);
        Ok(p)
    }

    /// Computes the Boolean sum and caches the first monomial message in one scan.
    ///
    /// Uses [`Self::monomial`]'s input, error and memory contracts. The
    /// caller still delivers the prepared polynomial before binding. With
    /// zero variables returns the circuit value and a complete prover,
    /// using one scalar per original input and gate for the evaluation.
    pub fn prepare_monomial(
        circuit: &'a Circuit<Q>,
        num_vars: usize,
        tables: &'a [Table<'a>],
        mode: Monomial,
    ) -> Result<(Q, Self), Error> {
        Self::monomial(circuit, num_vars, tables, None, mode)?.prepare_first()
    }

    pub(super) fn monomial_message(&self, mode: Monomial) -> RoundPolynomial<Q> {
        let ids = factors(self.circuit).expect("validated monomial");
        let ids = &ids[..self.circuit.degree_bound()];
        match &self.tables {
            Tables::Initial(columns) if matches!(columns[0], Table::Base(_)) => scan::<B, Sum>(
                ids,
                |id| {
                    let Table::Base(t) = columns[id] else {
                        unreachable!("uniform base inputs")
                    };
                    t
                },
                self.claim,
                mode,
                Q::embed,
            ),
            Tables::Initial(columns) => scan::<Q, [Sum; 3]>(
                ids,
                |id| {
                    let Table::Extension(t) = columns[id] else {
                        unreachable!("uniform extension inputs")
                    };
                    t
                },
                self.claim,
                mode,
                core::convert::identity,
            ),
            Tables::Uniform(columns) => scan::<Q, [Sum; 3]>(
                ids,
                |id| &columns[id],
                self.claim,
                mode,
                core::convert::identity,
            ),
            Tables::Fused(_) => unreachable!("monomial scans use separate folds"),
        }
    }
}

// Reject zero-degree children before descent. Accepted splits strictly
// decrease the remaining degree, limiting traversal to 31 gate visits
// even for deeply nested products by constants or shared subtrees.
fn factors(c: &Circuit<Q>) -> Result<[usize; MAX], Error> {
    fn visit(c: &Circuit<Q>, gate: usize, ids: &mut [usize]) -> Result<(), Error> {
        match c.gates()[gate] {
            Gate::Input(id) => {
                ids[0] = id;
                Ok(())
            }
            Gate::Mul(a, b) if c.degrees()[a] > 0 && c.degrees()[b] > 0 => {
                let (left, right) = ids.split_at_mut(c.degrees()[a]);
                visit(c, a, left)?;
                visit(c, b, right)
            }
            _ => Err(Error::InvalidGate),
        }
    }
    let d = c.degree_bound();
    if !(4..=MAX).contains(&d) {
        return Err(Error::InvalidGate);
    }
    let mut ids = [0; MAX];
    visit(c, c.output(), &mut ids[..d])?;
    Ok(ids)
}

// Gather typed pair slices once per round, including one per repeated factor.
fn scan<'a, F: Field + 'a, D: Dot<F, F> + Copy>(
    ids: &[usize],
    column: impl Fn(usize) -> &'a Mle<F>,
    sum: Option<Q>,
    mode: Monomial,
    lift: impl Fn(F) -> Q,
) -> RoundPolynomial<Q> {
    let mut tables: [&[[F; 2]]; MAX] = [&[]; MAX];
    for (out, &id) in tables.iter_mut().zip(ids) {
        *out = column(id).evaluations().as_chunks::<2>().0;
    }
    let tables = &tables[..ids.len()];
    let width = ids.len() + 1;
    let mut result: Vec<Q> = match mode {
        Monomial::Iterative => {
            let mut total = [F::ZERO; MAX + 1];
            for i in 0..tables[0].len() {
                let row = product::<F, { MAX + 1 }>(tables, i, sum.is_some());
                for (s, &x) in total[..width].iter_mut().zip(&row) {
                    *s += x;
                }
            }
            total[..width].iter().copied().map(lift).collect()
        }
        Monomial::Balanced => {
            let dots = balanced::<F, D>(tables, sum.is_some());
            dots[..width].iter().copied().map(D::finish).collect()
        }
    };
    if let Some(claim) = sum {
        result[1] = result[2..].iter().fold(claim, |s, &x| s + x);
    }
    RoundPolynomial::from_coefficients(result)
}

// Start from the first two factors at zero, one and their leading term.
// Descending updates preserve the previous row's coefficient at j - 1.
// Only a complete root can omit its final linear term.
#[inline]
fn product<F: Field, const W: usize>(tables: &[&[[F; 2]]], i: usize, omit_linear: bool) -> [F; W] {
    let [a, b] = tables[0][i];
    let [x, y] = tables[1][i];
    let mut p = [F::ZERO; W];
    p[0] = a * x;
    p[2] = (a + b) * (x + y);
    p[1] = p[0] + p[2] + b * y;
    for (k, t) in tables.iter().enumerate().skip(2) {
        let [a, b] = t[i];
        let delta = a + b;
        p[k + 1] = p[k] * delta;
        for j in (2..=k).rev() {
            p[j] = a * p[j] + delta * p[j - 1];
        }
        p[1] = if omit_linear && k + 1 == tables.len() {
            F::ZERO
        } else {
            a * p[1] + delta * p[0]
        };
        p[0] *= a;
    }
    p
}

// Both groups have two to eight factors. Each coefficient of the outer
// product is a dot product across every contributing index and suffix.
fn balanced<F: Field, D: Dot<F, F> + Copy>(
    tables: &[&[[F; 2]]],
    omit_linear: bool,
) -> [D; MAX + 1] {
    let (a, b) = tables.split_at(tables.len() / 2);
    let mut sums = [D::EMPTY; MAX + 1];
    for i in 0..tables[0].len() {
        let left = product::<F, { MAX / 2 + 1 }>(a, i, false);
        let right = product::<F, { MAX / 2 + 1 }>(b, i, false);
        sums[0].add([left[0]], [right[0]]);
        if !omit_linear {
            sums[1].add([left[0], left[1]], [right[1], right[0]]);
        }
        for (j, &x) in left[..=a.len()].iter().enumerate() {
            let start = 2usize.saturating_sub(j);
            for (dst, &y) in sums[j + start..].iter_mut().zip(&right[start..=b.len()]) {
                dst.add([x], [y]);
            }
        }
    }
    sums
}
