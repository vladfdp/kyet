//! CPU round construction choices.
pub(crate) mod fused;
pub(crate) mod mixed;
mod products;
mod scratch;
pub(crate) mod square;
use products::Products;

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
    /// Try a direct kernel first. Other shapes and missing sums fall back to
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
        if let Some(kernel) = Products::new(circuit, options.product, claim) {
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

    pub(crate) fn finish(self) -> RoundPolynomial<Q> {
        match self {
            Self::Product(r) => r.finish(),
            Self::Full(r) => r.finish(),
            Self::Scheduled(r) => r.finish(),
        }
    }
}
