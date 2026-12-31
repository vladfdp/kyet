//! Interactive sumcheck for arithmetic circuits on multilinear tables.
//!
//! The public statement fixes a circuit, input order, variable count and a
//! claimed sum over the Boolean cube. Each round fixes the next low index bit.
//! The prover evaluates ordinary products of multilinear extensions, including
//! away from the cube. All protocol values use the challenge field.
//!
//! Call [`Prover::round_polynomial`] and [`Verifier::receive_round`] before
//! choosing each fresh challenge. Bind that challenge on both sides. At the
//! end, check the [`EvaluationClaim`] against independent evaluations or
//! authenticated openings. A prover's own terminal values alone are insufficient.
//!
//! Use [`run_interactive`] for a local loop with caller-supplied challenges
//! and openings. [`Prover::prepare`] derives the sum and caches a message.
//! [`Prover::reference`] uses the portable full convolution. The producer
//! must keep message order even when the first round has been cached.
//!
//! The default build uses `no_std` and `alloc`. The optional `parallel` feature
//! links `std` and provides scoped and persistent workers on request. Enabling
//! the feature alone leaves the prover serial. Budget round scratch per
//! active range and a thread stack for each additional worker. Size checks
//! guard arithmetic and layout limits. They do not reserve the memory for
//! later folds or guarantee that allocations will succeed.
//!
//! This implementation is variable-time. Messages can reveal witness data.
//! The caller supplies the challenge source and any transcript or commitments.
//! Deterministic challenges in examples serve only to reproduce the computation.

#![no_std]

extern crate alloc;
#[cfg(feature = "parallel")]
extern crate std;

mod batch;
mod claim;
mod compressed;
mod direct;
mod driver;
mod eq;
mod error;
mod expression;
mod forms;
mod inputs;
mod kernels;
mod optimizer;
mod packed_selector;
mod prover;
mod round;
mod selector;
mod stream;
mod verifier;

pub use batch::{Batch, CombinedBatch, ProductBatch, ProductProver};
pub use claim::{EvaluationClaim, direct_claim, initial_claim};
pub use compressed::CompressedRound;
pub use direct::Direct;
pub use driver::{Delivery, run_interactive};
pub use eq::{EqualityMode, EqualityProver};
pub use error::Error;
pub use expression::{Circuit, Gate};
pub use forms::{FormMode, FormProver};
pub use inputs::Table;
pub use kernels::{Options, ProductKernel};
pub use optimizer::{CircuitOptions, CircuitPlan, CircuitProver};
pub use packed_selector::PackedSelectors;
#[cfg(feature = "parallel")]
pub use prover::PooledProver;
pub use prover::{MaskDelay, MaskedProver, Monomial, Prover};
pub use selector::{SelectorGroup, SelectorWeights};
pub use stream::{PackedBits, Source, StreamingProver};
pub use verifier::Verifier;

/// Full round message in ascending monomial order, with trailing zeros removed.
pub type RoundPolynomial<F> = kyet_polynomial::UnivariateCoefficientPolynomial<F>;

fn cube_size(num_vars: usize) -> Result<usize, Error> {
    if num_vars >= usize::BITS as usize {
        return Err(Error::ResourceLimit);
    }
    Ok(1usize << num_vars)
}
