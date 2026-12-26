//! Additional algorithms register independent, reusable plans here.

use super::{Binary64, Binary128, Runner, Shape};

/// Adds single-threaded Binary64 research candidates.
pub(super) fn binary64(_runners: &mut Vec<Runner<'_, Binary64>>, _shape: Shape, _shift: Binary64) {}
/// Adds single-threaded Binary128 research candidates.
pub(super) fn binary128(
    _runners: &mut Vec<Runner<'_, Binary128>>,
    _shape: Shape,
    _shift: Binary128,
) {
}
