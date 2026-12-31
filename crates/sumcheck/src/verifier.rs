use crate::{Circuit, CompressedRound, Error, EvaluationClaim, RoundPolynomial, cube_size};
use alloc::vec::Vec;
use kyet_field::BinaryField;
use kyet_polynomial::UnivariatePoly;

/// In characteristic two the two copies of the constant term cancel.
pub(crate) fn endpoint_sum<F: BinaryField>(g: &RoundPolynomial<F>) -> F {
    g.coefficients().iter().skip(1).fold(F::ZERO, |s, &x| s + x)
}

/// Interactive verifier holding the public degree bound, point and pending message.
///
/// A rejected round or challenge leaves the state unchanged. The caller must
/// bind the same public circuit and input order throughout the protocol.
#[derive(Debug)]
pub struct Verifier<F: BinaryField> {
    bound: usize,
    remaining: usize,
    point: Vec<F>,
    claim: F,
    pending: Option<RoundPolynomial<F>>,
}

impl<F: BinaryField> Verifier<F> {
    /// Starts from the public sum, reserving one scalar per variable.
    ///
    /// Rejects dimensions whose cube size does not fit in `usize`.
    /// The caller must choose a sufficiently large challenge field and
    /// sample each challenge independently and uniformly after receipt.
    /// Small fields can exercise algebra without providing useful soundness.
    pub fn new(circuit: &Circuit<F>, num_vars: usize, claim: F) -> Result<Self, Error> {
        cube_size(num_vars)?;
        Ok(Self {
            bound: circuit.degree_bound(),
            remaining: num_vars,
            point: Vec::with_capacity(num_vars),
            claim,
            pending: None,
        })
    }

    /// Returns the required sum after the challenges bound so far.
    pub fn claim(&self) -> F {
        self.claim
    }

    /// Validates a full polynomial before the next challenge is sampled.
    ///
    /// Rejects repeated or extra messages, excessive degree and incorrect
    /// endpoint sums. Takes ownership without copying the coefficients.
    /// The degree check applies to normalized coefficients. A pending
    /// polynomial retains the supplied vector's capacity, even if trailing
    /// zeros were removed. Limit external messages to `degree_bound + 1`
    /// coefficients before allocating their buffers.
    pub fn receive_round(&mut self, g: RoundPolynomial<F>) -> Result<(), Error> {
        self.expect_round()?;
        if g.degree().is_some_and(|degree| degree > self.bound) {
            return Err(Error::Degree);
        }
        if endpoint_sum(&g) != self.claim {
            return Err(Error::Endpoints);
        }
        self.pending = Some(g);
        Ok(())
    }

    fn expect_round(&self) -> Result<(), Error> {
        if self.remaining == 0 {
            return Err(Error::Finished);
        }
        if self.pending.is_some() {
            return Err(Error::PendingRound);
        }
        Ok(())
    }

    /// Accepts a fixed-width message and reconstructs its pending polynomial.
    ///
    /// Checks the round order and [`CompressedRound::decode`] requirements.
    /// The endpoint sum for positive degrees is implicit. Always validate
    /// the terminal claim against independent inputs.
    pub fn receive_compressed(&mut self, message: CompressedRound<F>) -> Result<(), Error> {
        self.expect_round()?;
        self.pending = Some(message.decode(self.bound, self.claim)?);
        Ok(())
    }

    /// Evaluates the accepted message and appends the next challenge.
    ///
    /// Rejects challenges before a message or after the last round.
    pub fn bind(&mut self, r: F) -> Result<(), Error> {
        if self.remaining == 0 {
            return Err(Error::Finished);
        }
        let g = self.pending.take().ok_or(Error::MissingRound)?;
        self.claim = g.evaluate(r);
        self.point.push(r);
        self.remaining -= 1;
        Ok(())
    }

    /// Returns the terminal obligation, or [`Error::Incomplete`] before all binds.
    ///
    /// Check it with [`EvaluationClaim::check`] even for zero variables.
    pub fn finish(self) -> Result<EvaluationClaim<F>, Error> {
        if self.remaining != 0 {
            return Err(Error::Incomplete);
        }
        Ok(EvaluationClaim {
            point: self.point,
            value: self.claim,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Gate;
    use alloc::vec;
    use kyet_field::{Field, Tower2 as T};

    #[test]
    fn rejected_round_does_not_change_the_claim_or_pending_message() {
        let circuit = Circuit::<T>::new(1, vec![Gate::Input(0)], 0).unwrap();
        let mut v = Verifier::new(&circuit, 1, T::ONE).unwrap();
        assert_eq!(v.bind(T::ZERO), Err(Error::MissingRound));
        assert_eq!(
            v.receive_round(RoundPolynomial::zero()),
            Err(Error::Endpoints)
        );
        let bad = RoundPolynomial::from_coefficients(vec![T::ZERO, T::ONE, T::ONE, T::ONE]);
        assert_eq!(v.receive_round(bad), Err(Error::Degree));
        v.receive_round(RoundPolynomial::from_coefficients(vec![T::ONE, T::ONE]))
            .unwrap();
        assert_eq!(
            v.receive_round(RoundPolynomial::zero()),
            Err(Error::PendingRound)
        );
        assert_eq!(v.claim(), T::ONE);
        v.bind(T::ONE).unwrap();
        assert_eq!(v.bind(T::ONE), Err(Error::Finished));
        let claim = v.finish().unwrap();
        assert_eq!(claim.check(&circuit, &[T::ONE]), Err(Error::Terminal));
        assert_eq!(claim.check(&circuit, &[T::ZERO]), Ok(()));
    }
}
