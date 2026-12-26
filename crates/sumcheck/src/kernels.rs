//! CPU round construction choices.
mod scratch;

use kyet_field::Quadratic128 as Q;

use crate::{Circuit, RoundPolynomial, round::Round};
use scratch::Scheduled;

/// Explicit CPU choices. The default computes all coefficients by convolution.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Visit reachable gates in postorder and reuse storage after each last read.
    pub schedule: bool,
    /// Schedule gates and skip unneeded linear coefficients when a sum is known.
    ///
    /// Only the root's aggregate linear term is reconstructed from the sum.
    pub prune: bool,
}

impl Options {
    pub(crate) fn needs_claim(self) -> bool {
        self.prune
    }
}

pub(crate) enum Accumulator<'a> {
    Full(Round<'a, Q>),
    Scheduled(Scheduled<'a>),
}

impl<'a> Accumulator<'a> {
    pub(crate) fn new(circuit: &'a Circuit<Q>, options: Options, claim: Option<Q>) -> Self {
        if options.schedule || options.prune {
            let sum = if options.prune { claim } else { None };
            Self::Scheduled(Scheduled::new(circuit, sum))
        } else {
            Self::Full(Round::new(circuit))
        }
    }

    #[inline]
    pub(crate) fn push(&mut self, pairs: &[(Q, Q)]) {
        match self {
            Self::Full(r) => r.push(pairs),
            Self::Scheduled(r) => r.push(pairs),
        }
    }

    pub(crate) fn finish(self) -> RoundPolynomial<Q> {
        match self {
            Self::Full(r) => r.finish(),
            Self::Scheduled(r) => r.finish(),
        }
    }
}
