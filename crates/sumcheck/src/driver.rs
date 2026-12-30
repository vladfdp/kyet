//! Optional local sequencing for the ordinary interactive prover and verifier.

use alloc::vec::Vec;
use kyet_field::Quadratic128 as Q;

use crate::{Circuit, CompressedRound, Error, Prover, Table, Verifier};

/// Field elements presented to the challenge callback of [`run_interactive`].
///
/// Agree on one format before starting. Neither format specifies bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Delivery {
    /// Ascending coefficients with high zeros removed. Zero has an empty slice.
    Full,
    /// The fixed-width elements of [`CompressedRound`], including padding.
    Compressed,
}

/// Runs both sides locally and returns the checked challenge point.
///
/// Before starting, the caller must bind the agreed circuit, ordered input
/// identities, field, variable count, claimed sum and delivery format. Include
/// any public commitments and application context. The driver supplies no
/// transcript, byte encoding, randomness, commitments or hiding.
///
/// After each message passes the verifier's checks, `sample` receives its
/// zero-based round index and the exact delivered field elements. Record
/// these before sampling a fresh independent uniform challenge. If an
/// application maintains a transcript, it owns all framing and binding.
/// Both formats reject an inconsistent local polynomial before sampling.
/// Compressed delivery then uses the running sum to reconstruct the linear term.
///
/// Once all challenges are bound, `openings` receives **only** the point.
/// Return independently evaluated or authenticated values in the agreed
/// input order, including unused columns. The driver checks the original
/// circuit and compares every opening with the local prover's result.
/// Zero variables skip sampling and still require openings at the empty point.
///
/// Errors from either callback or protocol state stop the run immediately.
/// External callback effects are not rolled back. Uses [`Prover::new`] and
/// [`Verifier::new`] storage, a temporary copy of each delivered message,
/// and terminal input values from both parties. No transcript is retained.
///
/// ```
/// use kyet_field::{Binary64 as B, Field, Quadratic128 as Q};
/// use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
/// use kyet_sumcheck::{Circuit, Delivery, Error, Table, run_interactive};
///
/// # fn main() -> Result<(), Error> {
/// let x = Mle::from_evaluations(vec![Q::ZERO, Q::ONE]).unwrap();
/// let circuit = Circuit::from_products(1, &[(Q::ONE, &[0, 0])])?;
/// let point = run_interactive(
///     &circuit, 1, &[Table::Extension(&x)], Q::ONE, Delivery::Compressed,
///     |round, elements| {
///         assert_eq!(round, 0);
///         assert_eq!(elements, &[Q::ZERO, Q::ONE]);
///         Ok::<_, Error>(Q::new(B::ZERO, B::ONE)) // Deterministic example only.
///     },
///     |r| Ok([r[0]]), // The public column is x itself.
/// )?;
/// assert_eq!(point.len(), 1);
/// # Ok(()) }
/// ```
///
/// The opening callback cannot obtain the prover's own values from the driver.
///
/// ```compile_fail,E0593
/// use kyet_field::{Field, Quadratic128 as Q};
/// use kyet_sumcheck::{Circuit, Delivery, Error, Table, run_interactive};
/// fn misuse(c: &Circuit<Q>, tables: &[Table<'_>]) -> Result<Vec<Q>, Error> {
///     run_interactive(c, 1, tables, Q::ONE, Delivery::Full,
///         |_, _| Ok::<_, Error>(Q::ONE),
///         |point: &[Q], prover_values: &[Q]| Ok(prover_values.to_vec()))
/// }
/// ```
pub fn run_interactive<E: From<Error>, O: AsRef<[Q]>>(
    circuit: &Circuit<Q>,
    num_vars: usize,
    tables: &[Table<'_>],
    sum: Q,
    delivery: Delivery,
    mut sample: impl FnMut(usize, &[Q]) -> Result<Q, E>,
    openings: impl FnOnce(&[Q]) -> Result<O, E>,
) -> Result<Vec<Q>, E> {
    let mut prover = Prover::new(circuit, num_vars, tables)?;
    let mut verifier = Verifier::new(circuit, num_vars, sum)?;
    for index in 0..num_vars {
        let g = prover.round_polynomial()?;
        let r = match delivery {
            Delivery::Full => {
                verifier.receive_round(g.clone())?;
                sample(index, g.coefficients())?
            }
            Delivery::Compressed => {
                // Encoding discards the linear coefficient, so check it locally first.
                if crate::verifier::endpoint_sum(&g) != verifier.claim() {
                    return Err(Error::Endpoints.into());
                }
                let message = CompressedRound::encode(&g, circuit.degree_bound())?;
                drop(g);
                verifier.receive_compressed(message.clone())?;
                sample(index, message.elements())?
            }
        };
        verifier.bind(r)?;
        prover.bind(r)?;
    }
    let terminal = verifier.finish()?;
    let local = prover.finish()?;
    let independent = openings(&terminal.point)?;
    let independent = independent.as_ref();
    terminal.check(circuit, independent)?;
    if local.as_slice() != independent {
        return Err(Error::Terminal.into());
    }
    Ok(terminal.point)
}
