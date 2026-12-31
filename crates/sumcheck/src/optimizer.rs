//! Public-graph compilation for interactive proofs.
mod demand;
mod material;
mod rewrite;

use demand::Demand;
use material::Material;

use crate::{
    Circuit, Error, Gate, RoundPolynomial, Table, initial_claim, inputs, round::Round,
    verifier::endpoint_sum,
};
use alloc::{vec, vec::Vec};
use kyet_field::{Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, UnivariatePoly};

fn remap(gate: Gate<Q>, ids: &[usize]) -> Gate<Q> {
    match gate {
        Gate::Add(a, b) => Gate::Add(ids[a], ids[b]),
        Gate::Mul(a, b) => Gate::Mul(ids[a], ids[b]),
        leaf => leaf,
    }
}

enum Graph {
    Plain(Circuit<Q>),
    Cut(Material),
}

impl Graph {
    fn circuit(&self) -> &Circuit<Q> {
        match self {
            Self::Plain(c) => c,
            Self::Cut(m) => &m.circuit,
        }
    }

    fn material(&self) -> Option<&Material> {
        match self {
            Self::Plain(_) => None,
            Self::Cut(m) => Some(m),
        }
    }
}

/// Selects optional compilation passes. All are off by default.
///
/// These choices affect only the prover. Use the original circuit, input
/// order and degree bound for verification and message compression.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CircuitOptions {
    /// Share gates with exactly the same structural key.
    pub cse: bool,
    /// Order both operands of every addition and multiplication.
    pub commute: bool,
    /// Extract common factors across sums, including one nested product level.
    pub factor: bool,
    /// Fold constants and identities, cancel even multiplicities, collect
    /// sums of squares and specialize square evaluation in characteristic two.
    pub simplify: bool,
    /// Stop regrouping when the estimated coefficient writes plus field
    /// products increase. This heuristic models dense convolution with
    /// optional specialized squares. It ignores demand, cuts and setup time.
    pub cost: bool,
    /// Compute sparse coefficient support and propagate demand from the root.
    /// Later rounds can recover the root linear term from the preceding
    /// message when the output supports that power.
    pub demand: bool,
    /// Build extension tables for selected affine gates before the first round.
    /// Caps the extra column payload at 64 MiB per proof.
    pub materialize: bool,
    /// When materializing affine columns, require predicted savings both
    /// locally and over the selected set. Uses a dense estimate even with
    /// sparse demand. Independent of regrouping cost.
    pub materialize_cost: bool,
}

/// Reuses a compiled circuit across independent proofs of the same shape.
///
/// Compilation never inspects the witness. The original circuit defines
/// the statement even if the compiled result has a smaller degree.
///
/// ```
/// use kyet_field::{Field, Quadratic128 as Q};
/// use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
/// use kyet_sumcheck::{Circuit, CircuitPlan, CircuitOptions, Gate::*, Table, Verifier};
/// let c = Circuit::new(1, vec![Input(0), Mul(0,0), Mul(0,0), Add(1,2)], 3)?;
/// let opts = CircuitOptions { cse:true, simplify:true, ..Default::default() };
/// let plan = CircuitPlan::new(&c, 1, opts)?;
/// let x = Mle::from_evaluations(vec![Q::ZERO,Q::ONE]).unwrap();
/// let tables = [Table::Extension(&x)];
/// let (sum,mut p) = plan.prepare(&tables)?;
/// assert_eq!(sum, Q::ZERO);
/// let mut v = Verifier::new(&c, 1, Q::ZERO)?;
/// v.receive_round(p.round_polynomial()?)?;
/// let r = Q::ONE; // Fixed only for this example.
/// p.bind(r)?;
/// v.bind(r)?;
/// assert_eq!(p.finish()?, [r]);
/// v.finish()?.check(&c, &[r])?;
/// # Ok::<(), kyet_sumcheck::Error>(())
/// ```
pub struct CircuitPlan<'a> {
    original: &'a Circuit<Q>,
    n: usize,
    graph: Graph,
    squares: bool,
    first: Option<Demand>,
    later: Option<Demand>,
}

impl<'a> CircuitPlan<'a> {
    /// Compiles a public circuit for a fixed number of variables.
    ///
    /// Checks cube and fold size limits. Rewriting uses linear temporary
    /// storage and O(g log g) work for g gates, with at most ten regroupings.
    /// Oversized regroupings leave the previous validated graph intact.
    /// Demand analysis adds up to three walks over the coefficient pairs
    /// of each product and stores linear metadata in the checked widths.
    pub fn new(c: &'a Circuit<Q>, n: usize, options: CircuitOptions) -> Result<Self, Error> {
        c.first_fold_bytes(n)?;
        let graph = rewrite::rewrite(c, options)?;
        let material = if options.materialize {
            Material::new(&graph, n, options.materialize_cost)?
        } else {
            None
        };
        let graph = match material {
            Some(m) => Graph::Cut(m),
            None => Graph::Plain(graph),
        };
        let (first, later) = if options.demand && n > 0 {
            let (first, later) = Demand::plans(graph.circuit(), options.simplify, n > 1);
            (Some(first), later)
        } else {
            (None, None)
        };
        Ok(Self {
            first,
            later,
            original: c,
            n,
            graph,
            squares: options.simplify,
        })
    }

    /// Returns the number of gates in the round evaluator.
    pub fn gate_count(&self) -> usize {
        self.graph.circuit().gates().len()
    }

    /// Returns the number of additional full-length extension columns.
    ///
    /// Each retains 16 × 2ⁿ bytes through binding, excluding metadata.
    pub fn materialized_columns(&self) -> usize {
        self.graph.material().map_or(0, Material::count)
    }

    fn demand(&self, later: bool) -> Option<&Demand> {
        if later {
            self.later.as_ref().or(self.first.as_ref())
        } else {
            self.first.as_ref()
        }
    }

    /// Returns products per evaluated suffix and coefficient scratch slots.
    ///
    /// Selects the later plan when requested and available, otherwise the
    /// first. This models evaluation, including the dense fallback for a
    /// zero-variable plan. Zero-variable proofs and even sums of constants
    /// skip evaluation. Sparse loops can inspect additional index pairs.
    ///
    /// Counts each specialized square once. Excludes input pairs, the
    /// output accumulator, folds, plan metadata and verification.
    pub fn round_work(&self, later: bool) -> (usize, usize) {
        if let Some(plan) = self.demand(later) {
            return (plan.products(), plan.slots());
        }
        let c = self.graph.circuit();
        let width = |i: usize| c.degrees()[i] + 1;
        let products = c
            .gates()
            .iter()
            .map(|&g| match g {
                Gate::Mul(a, b) if self.squares && a == b => width(a),
                Gate::Mul(a, b) => width(a) * width(b),
                _ => 0,
            })
            .sum();
        (products, c.offsets()[self.gate_count()])
    }

    /// Validates table count and dimensions and returns the sum and prover.
    ///
    /// Derives the sum from a cached first message, or evaluates one row
    /// for zero variables. Each round uses coefficient scratch, one pair
    /// per input in dense mode and a full polynomial. Demand mode retains
    /// one copy of each nonfinal message only for linear reconstruction.
    /// Affine preparation adds the selected columns and up to eight
    /// temporary extension values per preparation gate (8 MiB maximum).
    pub fn prepare<'p>(&'p self, tables: &'p [Table<'p>]) -> Result<(Q, CircuitProver<'p>), Error> {
        inputs::validate(self.original, self.n, tables)?;
        let mut p = CircuitProver {
            plan: self,
            tables,
            folded: self
                .graph
                .material()
                .map_or_else(Vec::new, |m| m.columns(self.n, tables)),
            point: if self
                .graph
                .material()
                .is_some_and(|m| m.sources().len() < tables.len())
            {
                Vec::with_capacity(self.n)
            } else {
                Vec::new()
            },
            remaining: self.n,
            cached: None,
            pending: false,
            claim: None,
        };
        let sum = if self.n == 0 {
            initial_claim(self.original, 0, tables)?
        } else {
            let g = p.compute();
            let sum = endpoint_sum(&g);
            p.cached = Some(g);
            sum
        };
        Ok((sum, p))
    }
}

/// A prepared proof with the same interactive ordering as [`crate::Prover`].
pub struct CircuitProver<'a> {
    plan: &'a CircuitPlan<'a>,
    tables: &'a [Table<'a>],
    // Initially just the affine columns. After binding, surviving
    // original columns precede the in-place folded affine columns.
    folded: Vec<Mle<Q>>,
    point: Vec<Q>,
    remaining: usize,
    cached: Option<RoundPolynomial<Q>>,
    pending: bool,
    claim: Option<Q>,
}

impl CircuitProver<'_> {
    fn pair(&self, i: usize, j: usize) -> (Q, Q) {
        let k = 2 * j;
        let column = if self.remaining == self.plan.n {
            let original = |id: usize| (self.tables[id].value(k), self.tables[id].value(k + 1));
            let Some(m) = self.plan.graph.material() else {
                return original(i);
            };
            if let Some(&id) = m.sources().get(i) {
                return original(id);
            }
            i - m.sources().len()
        } else {
            i
        };
        let values = self.folded[column].evaluations();
        (values[k], values[k + 1])
    }

    fn compute(&self) -> RoundPolynomial<Q> {
        let c = self.plan.graph.circuit();
        // A constant contributes once for the last variable and an even
        // number of times earlier. The input-free cube can be enormous.
        if c.degree_bound() == 0 && self.remaining > 1 {
            return RoundPolynomial::from_coefficients(Vec::new());
        }
        let count = 1usize << (self.remaining - 1);
        if let Some(d) = self.plan.demand(self.remaining != self.plan.n) {
            return d.round(c, count, |i, j| self.pair(i, j), self.claim);
        }
        let mut round = if self.plan.squares {
            Round::with_squares(c)
        } else {
            Round::new(c)
        };
        let mut pairs = vec![(Q::ZERO, Q::ZERO); c.input_count()];
        for j in 0..count {
            for (i, pair) in pairs.iter_mut().enumerate() {
                *pair = self.pair(i, j);
            }
            round.push(&pairs);
        }
        round.finish()
    }

    /// Delivers the next full polynomial once. Rejects a pending or extra round.
    pub fn round_polynomial(&mut self) -> Result<RoundPolynomial<Q>, Error> {
        if self.remaining == 0 {
            return Err(Error::Finished);
        }
        if self.pending {
            return Err(Error::PendingRound);
        }
        let g = self.cached.take().unwrap_or_else(|| self.compute());
        // Reuse the cache to track the delivered polynomial. Only the
        // next aggregate may depend on its evaluation at the challenge.
        if self.remaining > 1 && self.plan.later.is_some() {
            self.cached = Some(g.clone());
        }
        self.pending = true;
        Ok(g)
    }

    /// Fixes the next variable after message delivery. Rejects early or extra binds.
    ///
    /// The first binding allocates one half-length table per surviving
    /// original input and folds any additional columns in place.
    /// Later folds reuse these buffers in place.
    pub fn bind(&mut self, r: Q) -> Result<(), Error> {
        if self.remaining == 0 {
            return Err(Error::Finished);
        }
        if !self.pending {
            return Err(Error::MissingRound);
        }
        self.claim = self.cached.take().map(|g| g.evaluate(r));
        for t in &mut self.folded {
            t.fold_in_place(r).expect("remaining variable");
        }
        let material = self.plan.graph.material();
        if material.is_some_and(|m| m.sources().len() < self.tables.len()) {
            self.point.push(r);
        }
        if self.remaining == self.plan.n {
            self.folded = if let Some(m) = material {
                let mut all = Vec::with_capacity(m.circuit.input_count());
                all.extend(m.sources().iter().map(|&i| self.tables[i].first_fold(r)));
                all.append(&mut self.folded);
                all
            } else {
                self.tables.iter().map(|t| t.first_fold(r)).collect()
            };
        }
        self.pending = false;
        self.remaining -= 1;
        Ok(())
    }

    /// Returns one evaluation per original input, including unused inputs.
    ///
    /// Fails with [`Error::Incomplete`] while variables remain unbound.
    /// With affine materialization, releases the working columns before
    /// evaluating omitted originals one at a time (one half-table scratch).
    pub fn finish(self) -> Result<Vec<Q>, Error> {
        if self.remaining != 0 {
            return Err(Error::Incomplete);
        }
        if self.plan.n == 0 {
            return Ok(self.tables.iter().map(|t| t.value(0)).collect());
        }
        let Some(m) = self.plan.graph.material() else {
            return Ok(self.folded.iter().map(|t| t.evaluations()[0]).collect());
        };
        let mut values = vec![Q::ZERO; self.tables.len()];
        for (&i, t) in m.sources().iter().zip(&self.folded) {
            values[i] = t.evaluations()[0];
        }
        drop(self.folded);
        let mut sources = m.sources().iter().copied().peekable();
        for (i, t) in self.tables.iter().enumerate() {
            if sources.next_if_eq(&i).is_some() {
                continue;
            }
            let mut work = t.first_fold(self.point[0]);
            for &r in &self.point[1..] {
                work.fold_in_place(r).expect("one variable per challenge");
            }
            values[i] = work.evaluations()[0];
        }
        Ok(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Gate::*;

    #[test]
    fn errors_and_reuse() {
        let c = Circuit::new(1, vec![Input(0)], 0).unwrap();
        let x = Mle::from_evaluations(vec![Q::ONE, Q::ZERO]).unwrap();
        let t = [Table::Extension(&x)];
        for n in [usize::BITS as usize - 1, usize::BITS as usize] {
            assert!(matches!(
                CircuitPlan::new(&c, n, CircuitOptions::default()),
                Err(Error::ResourceLimit)
            ));
        }
        let plan = CircuitPlan::new(&c, 1, CircuitOptions::default()).unwrap();
        assert!(matches!(plan.prepare(&[]), Err(Error::InputCount)));
        assert!(matches!(
            CircuitPlan::new(&c, 0, CircuitOptions::default())
                .unwrap()
                .prepare(&t),
            Err(Error::Dimension)
        ));
        assert_eq!(plan.prepare(&t).unwrap().1.finish(), Err(Error::Incomplete));
        for r in [Q::ZERO, Q::ONE] {
            let (s, mut p) = plan.prepare(&t).unwrap();
            assert_eq!(s, Q::ONE);
            assert_eq!(p.bind(r), Err(Error::MissingRound));
            p.round_polynomial().unwrap();
            assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
            p.bind(r).unwrap();
            assert_eq!(p.round_polynomial(), Err(Error::Finished));
            assert_eq!(p.bind(r), Err(Error::Finished));
            assert_eq!(p.finish().unwrap(), [Q::ONE + r]);
        }
    }

    #[test]
    fn square_reuses_the_full_plan_without_tracking_a_claim() {
        let c = Circuit::new(1, vec![Input(0), Mul(0, 0)], 1).unwrap();
        let x = Mle::from_evaluations(vec![Q::ZERO, Q::ONE, Q::ONE, Q::ONE]).unwrap();
        let t = [Table::Extension(&x)];
        for simplify in [false, true] {
            let options = CircuitOptions {
                demand: true,
                simplify,
                ..Default::default()
            };
            let plan = CircuitPlan::new(&c, 2, options).unwrap();
            assert!(plan.first.is_some() && plan.later.is_none());
            assert!(plan.demand(true).is_some());
            assert_eq!(plan.round_work(false), plan.round_work(true));
            let (s, mut p) = plan.prepare(&t).unwrap();
            assert_eq!(s, Q::ONE);
            assert!(p.cached.is_some());
            assert_eq!(p.bind(Q::ZERO), Err(Error::MissingRound));
            assert_eq!(
                p.round_polynomial().unwrap().coefficients(),
                &[Q::ONE, Q::ZERO, Q::ONE]
            );
            assert!(p.cached.is_none());
            assert_eq!(p.round_polynomial(), Err(Error::PendingRound));
            p.bind(Q::ZERO).unwrap();
            assert!(p.claim.is_none());
            assert_eq!(
                p.round_polynomial().unwrap().coefficients(),
                &[Q::ZERO, Q::ZERO, Q::ONE]
            );
            p.bind(Q::ONE).unwrap();
            assert_eq!(p.finish().unwrap(), [Q::ONE]);
        }
    }

    #[test]
    fn first_message_can_be_constant_even_when_later_ones_are_linear() {
        let c = Circuit::new(1, vec![Input(0)], 0).unwrap();
        let x = Mle::from_evaluations(vec![Q::ZERO, Q::ZERO, Q::ONE, Q::ONE]).unwrap();
        let t = [Table::Extension(&x)];
        let opts = CircuitOptions {
            demand: true,
            ..Default::default()
        };
        let plan = CircuitPlan::new(&c, 2, opts).unwrap();
        assert!(plan.later.is_some());
        let (_, mut p) = plan.prepare(&t).unwrap();
        assert_eq!(p.round_polynomial().unwrap().coefficients(), &[Q::ONE]);
        p.bind(Q::ZERO).unwrap();
        assert_eq!(p.claim, Some(Q::ONE));
        assert_eq!(
            p.round_polynomial().unwrap().coefficients(),
            &[Q::ZERO, Q::ONE]
        );
        p.bind(Q::ONE).unwrap();
        assert_eq!(p.finish().unwrap(), [Q::ONE]);
    }

    #[test]
    fn huge_constant_cube() {
        let c = Circuit::new(0, vec![Constant(Q::ONE)], 0).unwrap();
        let n = usize::BITS as usize - 1;
        let plan = CircuitPlan::new(&c, n, CircuitOptions::default()).unwrap();
        let (s, mut p) = plan.prepare(&[]).unwrap();
        assert_eq!(s, Q::ZERO);
        for i in 0..n {
            let g = p.round_polynomial().unwrap();
            assert_eq!(g.coefficients().len(), usize::from(i + 1 == n));
            p.bind(Q::ZERO).unwrap();
        }
        assert!(p.finish().unwrap().is_empty());
    }
}
#[cfg(test)]
mod policy_tests {
    use super::*;
    use Gate::*;
    use kyet_field::Binary64 as B;

    // The historical masks use the same filter setting for both passes.
    fn options(mask: u8) -> CircuitOptions {
        let cost = mask & 16 != 0;
        CircuitOptions {
            cse: mask & 1 != 0,
            commute: mask & 2 != 0,
            factor: mask & 4 != 0,
            simplify: mask & 8 != 0,
            cost,
            demand: mask & 32 != 0,
            materialize: mask & 64 != 0,
            materialize_cost: cost ^ (mask & 128 != 0),
        }
    }

    // (AB + AC)(AB · AC)(D + E). Factoring adds a product because AB
    // and AC remain live. Both B + C and D + E are cheap affine sums.
    fn shared_products() -> Circuit<Q> {
        Circuit::new(
            5,
            vec![
                Input(0),
                Input(1),
                Input(2),
                Input(3),
                Input(4),
                Mul(0, 1),
                Mul(0, 2),
                Add(5, 6),
                Mul(5, 6),
                Mul(7, 8),
                Add(3, 4),
                Mul(9, 10),
            ],
            11,
        )
        .unwrap()
    }

    #[test]
    fn regrouping_and_affine_filters_act_independently() {
        let c = shared_products();
        // On the first suffix A = B = D = X, C = 1 + X and E = 0.
        // AC vanishes at both endpoints, but its product with AB gives
        // a nonzero polynomial. The second suffix contributes nothing.
        let (z, o) = (Q::ZERO, Q::ONE);
        let x = Mle::from_evaluations(vec![z, o, z, z]).unwrap();
        let y = Mle::from_evaluations(vec![o, z, z, z]).unwrap();
        let zero = Mle::from_evaluations(vec![z; 4]).unwrap();
        let tables = [&x, &x, &y, &x, &zero].map(Table::Extension);

        for (mask, gates, columns, products) in [
            (68, 11, 2, 50),  // neither filter
            (84, 12, 0, 46),  // both filters
            (196, 13, 0, 50), // affine filter only
            (212, 10, 1, 46), // regrouping filter only
        ] {
            let plan = CircuitPlan::new(&c, 2, options(mask)).unwrap();
            assert_eq!(plan.gate_count(), gates, "mask {mask}");
            assert_eq!(plan.materialized_columns(), columns, "mask {mask}");
            assert_eq!(plan.round_work(false).0, products, "mask {mask}");
            assert_eq!(plan.graph.circuit().degree_bound(), 7, "mask {mask}");
            if let Some(m) = plan.graph.material() {
                assert_eq!(m.sources(), [0, 1, 2], "mask {mask}");
            }
            let (claim, mut prover) = plan.prepare(&tables).unwrap();
            assert_eq!(claim, z, "mask {mask}");
            let first = prover.round_polynomial().unwrap();
            assert_eq!(first.coefficients(), &[z, z, z, z, z, o, o], "mask {mask}");
        }
    }

    #[test]
    fn redundant_high_masks_reproduce_historical_plans() {
        // A sufficiently long constant scaling chain pays for a column
        // even with the affine filter enabled. No originals remain live.
        let y = Q::new(B::ZERO, B::ONE);
        let mut gates = vec![Input(0), Constant(y)];
        for i in [0, 2, 3, 4, 5, 6] {
            gates.push(Mul(i, 1));
        }
        let scaled = Circuit::new(1, gates, 7).unwrap();
        let sparse = Circuit::new(
            2,
            vec![
                Input(0),
                Input(1),
                Add(1, 0),
                Mul(2, 2),
                Mul(3, 3),
                Mul(3, 4),
            ],
            5,
        )
        .unwrap();
        for c in [shared_products(), scaled, sparse] {
            let mut checked = 0;
            for mask in 128u8..=u8::MAX {
                let historical = if mask & 64 == 0 {
                    mask ^ 128 // Columns disabled, so the affine filter is idle.
                } else if mask & 12 == 0 {
                    mask ^ (128 | 16) // No regrouping, so only the affine filter matters.
                } else {
                    continue;
                };
                let high = CircuitPlan::new(&c, 2, options(mask)).unwrap();
                let low = CircuitPlan::new(&c, 2, options(historical)).unwrap();
                assert_eq!(high.graph.circuit(), low.graph.circuit(), "mask {mask}");
                assert_eq!(
                    high.graph.material().map(Material::sources),
                    low.graph.material().map(Material::sources),
                    "mask {mask}"
                );
                assert_eq!(
                    high.materialized_columns(),
                    low.materialized_columns(),
                    "mask {mask}"
                );
                for later in [false, true] {
                    assert_eq!(
                        high.round_work(later),
                        low.round_work(later),
                        "mask {mask}, later {later}"
                    );
                }
                checked += 1;
            }
            assert_eq!(checked, 80);
        }
    }
}

#[cfg(test)]
mod retained_state {
    use super::*;
    use Gate::*;
    use kyet_field::Binary64 as B;

    const Y: Q = Q::new(B::ZERO, B::ONE);

    #[test]
    fn retaining_every_original_needs_no_challenge_history() {
        // A=x and B=y. The square uses the new column while AB keeps both originals.
        let c = Circuit::new(
            2,
            vec![
                Input(0),
                Input(1),
                Add(0, 1),
                Mul(2, 2),
                Mul(0, 1),
                Add(3, 4),
            ],
            5,
        )
        .unwrap();
        let a = Mle::from_evaluations(vec![Q::ZERO, Q::ONE, Q::ZERO, Q::ONE]).unwrap();
        let b = Mle::from_evaluations(vec![Q::ZERO, Q::ZERO, Q::ONE, Q::ONE]).unwrap();
        let tables = [Table::Extension(&a), Table::Extension(&b)];
        for demand in [false, true] {
            let options = CircuitOptions {
                materialize: true,
                demand,
                ..Default::default()
            };
            let plan = CircuitPlan::new(&c, 2, options).unwrap();
            assert_eq!(plan.materialized_columns(), 1);
            assert_eq!(plan.graph.material().unwrap().sources(), &[0, 1]);
            let (sum, mut p) = plan.prepare(&tables).unwrap();
            assert_eq!(sum, Q::ONE);
            assert_eq!(p.point.capacity(), 0);
            assert_eq!(
                p.round_polynomial().unwrap().coefficients(),
                &[Q::ONE, Q::ONE]
            );
            p.bind(Y).unwrap();
            assert!(p.point.is_empty());
            assert_eq!(
                p.round_polynomial().unwrap().coefficients(),
                &[Y.square(), Y, Q::ONE]
            );
            p.bind(Y + Q::ONE).unwrap();
            assert!(p.point.is_empty());
            assert_eq!(p.finish().unwrap(), [Y, Y + Q::ONE]);
        }
    }

    #[test]
    fn an_empty_message_still_supplies_the_next_claim() {
        // A=y and B=1+y vanish in product on the cube. The second round
        // recovers the linear coefficient of X+X² from 0 and the leading 1.
        let c = Circuit::new(2, vec![Input(0), Input(1), Mul(0, 1)], 2).unwrap();
        let a = Mle::from_evaluations(vec![Q::ZERO, Q::ZERO, Q::ONE, Q::ONE]).unwrap();
        let b = Mle::from_evaluations(vec![Q::ONE, Q::ONE, Q::ZERO, Q::ZERO]).unwrap();
        let tables = [Table::Extension(&a), Table::Extension(&b)];
        let options = CircuitOptions {
            demand: true,
            ..Default::default()
        };
        let plan = CircuitPlan::new(&c, 2, options).unwrap();
        assert!(plan.later.is_some());
        let (sum, mut p) = plan.prepare(&tables).unwrap();
        assert_eq!(sum, Q::ZERO);
        assert!(p.round_polynomial().unwrap().coefficients().is_empty());
        assert!(p.cached.is_some());
        p.bind(Y + Q::ONE).unwrap();
        assert_eq!(p.claim, Some(Q::ZERO));
        assert_eq!(
            p.round_polynomial().unwrap().coefficients(),
            &[Q::ZERO, Q::ONE, Q::ONE]
        );
        assert!(p.cached.is_none());
        p.bind(Y).unwrap();
        assert_eq!(p.finish().unwrap(), [Y, Q::ONE + Y]);
    }
}
