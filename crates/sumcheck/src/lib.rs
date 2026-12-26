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
//! This variable-time implementation uses `alloc`. It supplies neither hiding,
//! commitments, challenge generation nor a transcript. Deterministic challenges
//! in the interactive example serve only to reproduce the computation.

#![no_std]

extern crate alloc;
#[cfg(feature = "parallel")]
extern crate std;

mod batch;
mod claim;
mod compressed;
mod direct;
mod eq;
mod error;
mod expression;
mod forms;
mod inputs;
mod kernels;
mod packed_selector;
mod prover;
mod round;
mod selector;
mod stream;
mod verifier;

pub use batch::{Batch, CombinedBatch, ProductBatch, ProductProver};
pub use claim::{EvaluationClaim, initial_claim};
pub use compressed::CompressedRound;
pub use direct::Direct;
pub use eq::{EqualityMode, EqualityProver};
pub use error::Error;
pub use expression::{Circuit, Gate};
pub use forms::{FormMode, FormProver};
pub use inputs::Table;
pub use kernels::{Options, ProductKernel};
pub use packed_selector::PackedSelectors;
pub use prover::{Monomial, Prover};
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
