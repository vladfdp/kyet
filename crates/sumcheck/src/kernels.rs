//! CPU round construction choices.
pub(crate) mod fused;
pub(crate) mod mixed;
mod products;
mod scratch;
pub(crate) mod square;
use products::Products;
pub(crate) use products::{product, triple_at};

use kyet_field::Quadratic128 as Q;

use crate::{Circuit, RoundPolynomial, round::Round};
use scratch::Scheduled;

/// Requested algorithm for the round output, including bounded interpolation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProductKernel {
    /// Use the general gate evaluator.
    #[default]
    Schoolbook,
    /// Accumulate both endpoints and the leading coefficient of two affine factors.
    QuadraticThree,
    /// Accumulate only constant and leading coefficients, using a known sum.
    QuadraticClaim,
    /// Recover the root linear term of three affine factors from a known sum.
    CubicClaim,
    /// Evaluate three affine factors at the embedded degree-64 generator
    /// and interpolate with the known sum, constant and leading coefficient.
    CubicAlpha,
    /// For degrees 4 through 16, evaluate the circuit on distinct basis
    /// words and use Newton interpolation, without requiring the sum.
    Interpolate,
}

/// Explicit CPU choices. The default computes all coefficients by convolution.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Build and cache the next message during each nonterminal binding.
    /// The caller must still deliver it before choosing the next challenge.
    pub fuse: bool,
    /// Use native heterogeneous arithmetic for the entire first message.
    /// This overrides other message kernels until the first binding.
    pub native: bool,
    /// Try a direct kernel first. Without a sum the quadratic uses three
    /// products. Other shapes and missing cubic sums fall back to
    /// the general evaluator with the remaining options.
    pub product: ProductKernel,
    /// Visit reachable gates in postorder and reuse storage after each last read.
    pub schedule: bool,
    /// Double coefficient indices and square each coefficient for equal gate IDs.
    /// This applies to the full and scheduled evaluators.
    pub squares: bool,
    /// Schedule gates and skip unneeded linear coefficients when a sum is known.
    ///
    /// Only the root's aggregate linear term is reconstructed from the sum.
    pub prune: bool,
}

impl Options {
    /// Selects direct roots first and schedules general graphs with unused gates.
    pub(crate) fn selected(circuit: &Circuit<Q>, tables: &[crate::Table<'_>], known: bool) -> Self {
        let product = products::direct(circuit);
        let general = product == ProductKernel::Schoolbook;
        // Native buffers supersede square specialization on the first scan.
        // Keep doubled indices for nonlinear squares, and limit native
        // dispatch to the degree range measured on the general graphs.
        let mut native = circuit.degree_bound() != 0
            && (general || (!known && product == ProductKernel::CubicClaim));
        let mut narrow = false;
        let mut squares = false;
        if general || native {
            for (gate, &degree) in circuit.gates().iter().zip(circuit.degrees()) {
                native &= degree <= 8;
                match *gate {
                    crate::Gate::Input(i) => {
                        narrow |= !matches!(tables[i], crate::Table::Extension(_))
                    }
                    crate::Gate::Mul(a, b) if a == b => {
                        squares = true;
                        native &= degree <= 2;
                    }
                    _ => {}
                }
            }
        }
        Self {
            product,
            squares,
            // The native first scan traverses the whole graph. Schedule the
            // general fallback whenever there is unreachable work instead.
            native: native && narrow && !circuit.has_unused_gates(),
            schedule: circuit.has_unused_gates(),
            ..Self::default()
        }
    }

    pub(crate) fn needs_claim(self) -> bool {
        self.prune
            || matches!(
                self.product,
                ProductKernel::QuadraticClaim
                    | ProductKernel::CubicClaim
                    | ProductKernel::CubicAlpha
            )
    }
}

pub(crate) enum Accumulator<'a> {
    Full(Round<'a, Q>),
    Scheduled(Scheduled<'a>),
    Product(Products<'a>),
}

impl<'a> Accumulator<'a> {
    pub(crate) fn new(circuit: &'a Circuit<Q>, options: Options, claim: Option<Q>) -> Self {
        let method = match (options.product, claim) {
            (ProductKernel::QuadraticClaim, None) => ProductKernel::QuadraticThree,
            _ => options.product,
        };
        if let Some(kernel) = Products::new(circuit, method, claim) {
            return Self::Product(kernel);
        }
        if options.schedule || options.prune {
            let sum = if options.prune { claim } else { None };
            if options.squares {
                Self::Scheduled(Scheduled::with_squares(circuit, sum))
            } else {
                Self::Scheduled(Scheduled::new(circuit, sum))
            }
        } else if options.squares {
            Self::Full(Round::with_squares(circuit))
        } else {
            Self::Full(Round::new(circuit))
        }
    }

    #[inline]
    pub(crate) fn push(&mut self, pairs: &[(Q, Q)]) {
        match self {
            Self::Product(r) => r.push(pairs),
            Self::Full(r) => r.push(pairs),
            Self::Scheduled(r) => r.push(pairs),
        }
    }

    /// Combines disjoint suffix ranges before any global claim reconstruction.
    #[cfg(feature = "parallel")]
    pub(crate) fn merge(&mut self, other: Self) {
        match (self, other) {
            (Self::Full(a), Self::Full(b)) => a.merge(b),
            (Self::Scheduled(a), Self::Scheduled(b)) => a.merge(b),
            (Self::Product(a), Self::Product(b)) => a.merge(b),
            _ => unreachable!("all workers use the same accumulator"),
        }
    }

    pub(crate) fn finish(self) -> RoundPolynomial<Q> {
        match self {
            Self::Product(r) => r.finish(),
            Self::Full(r) => r.finish(),
            Self::Scheduled(r) => r.finish(),
        }
    }
}

#[cfg(test)]
mod policy_tests {
    use super::{Accumulator, Circuit, Options, ProductKernel::*, Q};
    use crate::{Gate::*, Table};
    use alloc::vec;
    use kyet_field::Field;
    use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;

    #[test]
    fn direct_products_use_the_designated_output_and_track_the_next_claim() {
        let x = Mle::from_evaluations(vec![Q::ZERO, Q::ONE]).unwrap();
        let columns = [Table::Extension(&x); 3];
        let gates = vec![
            Input(1),
            Input(0),
            Input(2),
            Mul(0, 1),
            Mul(3, 2),
            Mul(2, 3),
            Mul(1, 1),
            Add(4, 5),
        ];
        for (root, method) in [
            (3, QuadraticClaim),
            (4, CubicClaim),
            (5, CubicClaim),
            (6, QuadraticClaim),
        ] {
            let c = Circuit::new(3, gates.clone(), root).unwrap();
            for known in [false, true] {
                let options = Options::selected(&c, &columns, known);
                assert_eq!(options.product, method);
                assert!(options.needs_claim());
                // Even a direct cubic may need the general evaluator on
                // its first message. Scheduling skips the unused square.
                assert_eq!(options.squares, !known && method == CubicClaim);

                // A quadratic without a sum uses both endpoints. A cubic
                // without a sum falls back until the first binding.
                let mut first = Accumulator::new(&c, options, known.then_some(Q::ONE));
                assert_eq!(
                    matches!(&first, Accumulator::Product(_)),
                    known || method == QuadraticClaim
                );
                first.push(&[(Q::ZERO, Q::ONE); 3]);
                let mut expected = vec![Q::ZERO; c.degree_bound() + 1];
                expected[c.degree_bound()] = Q::ONE;
                assert_eq!(first.finish().coefficients(), expected);

                // An intentionally false sum distinguishes reconstruction
                // from the endpoint-based kernel after a claim is available.
                let mut next = Accumulator::new(&c, options, Some(Q::ZERO));
                assert!(matches!(&next, Accumulator::Product(_)));
                next.push(&[(Q::ZERO, Q::ONE); 3]);
                expected[1] = Q::ONE;
                assert_eq!(next.finish().coefficients(), expected);
            }
        }
    }

    #[test]
    fn a_matching_degree_alone_cannot_enable_claim_reconstruction() {
        let x = Mle::from_evaluations(vec![Q::ZERO, Q::ONE]).unwrap();
        let columns = [Table::Extension(&x); 2];
        let gates = vec![
            Input(0),
            Input(1),
            Mul(0, 1),
            Add(2, 0),
            Constant(Q::ONE),
            Mul(2, 4),
            Mul(3, 1),
            Mul(2, 2),
        ];
        // AB+A, (AB)·1, (AB+A)B and (AB)² all have a product subgraph.
        for root in [3, 5, 6, 7] {
            let c = Circuit::new(2, gates.clone(), root).unwrap();
            for known in [false, true] {
                let options = Options::selected(&c, &columns, known);
                assert_eq!(options.product, Schoolbook);
                assert!(!options.needs_claim());
                let round = Accumulator::new(&c, options, known.then_some(Q::ZERO));
                assert!(!matches!(round, Accumulator::Product(_)));
            }
        }
    }

    #[test]
    fn native_dispatch_respects_field_degree_and_claim_availability() {
        use kyet_field::Binary64 as B;
        let x = Mle::from_evaluations(vec![B::ZERO, B::ONE]).unwrap();
        let y = Mle::from_evaluations(vec![Q::ZERO, Q::ONE]).unwrap();
        let narrow = [Table::Base(&x); 2];
        let wide = [Table::Extension(&y); 2];
        let mut gates = vec![Input(0), Input(1), Mul(0, 1)];
        for degree in 3..=9 {
            gates.push(Mul(degree - 1, 1));
            let c = Circuit::new(2, gates.clone(), degree).unwrap();
            assert_eq!(c.degree_bound(), degree);
            for known in [true, false] {
                assert!(!Options::selected(&c, &wide, known).native);
                assert_eq!(
                    Options::selected(&c, &narrow, known).native,
                    degree <= 8 && (degree != 3 || !known)
                );
            }
        }
        // The unhinted cubic falls back to the reachable schedule on
        // its first message. An unused nonlinear square must not run.
        gates.push(Mul(2, 2));
        let c = Circuit::new(2, gates, 3).unwrap();
        let options = Options::selected(&c, &narrow, false);
        assert!(options.squares && !options.native && options.schedule);
        assert!(matches!(
            Accumulator::new(&c, options, None),
            Accumulator::Scheduled(_)
        ));
        assert_eq!(options.product, CubicClaim);
    }

    #[test]
    fn native_first_does_not_replace_nonlinear_squares() {
        use kyet_field::Binary64 as B;
        let x = Mle::from_evaluations(vec![B::ZERO, B::ONE]).unwrap();
        let columns = [Table::Base(&x)];
        let mut gates = vec![Input(0), Mul(0, 0), Add(0, 1)];
        let c = Circuit::new(1, gates.clone(), 2).unwrap();
        let options = Options::selected(&c, &columns, false);
        assert!(options.squares && options.native);
        gates.push(Mul(1, 1));
        for degree in 2..=10 {
            let root = gates.len() - 1;
            let c = Circuit::new(1, gates.clone(), root).unwrap();
            assert_eq!(c.degree_bound(), 1 << degree);
            let options = Options::selected(&c, &columns, false);
            assert!(options.squares && !options.native);
            gates.push(Mul(root, root));
        }
    }
}
