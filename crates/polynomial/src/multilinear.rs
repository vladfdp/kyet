use alloc::vec::Vec;
use core::fmt;
use kyet_field::{ExtensionField, Field};

/// A point with a different number of coordinates than required.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PointDimensionError {
    /// The required number of coordinates.
    pub expected: usize,
    /// The provided number of coordinates.
    pub actual: usize,
}

impl PointDimensionError {
    pub(crate) fn check(expected: usize, actual: usize) -> Result<(), Self> {
        if expected == actual {
            Ok(())
        } else {
            Err(Self { expected, actual })
        }
    }
}

impl fmt::Display for PointDimensionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "expected {} point coordinates, received {}",
            self.expected, self.actual
        )
    }
}

impl core::error::Error for PointDimensionError {}

/// Multilinear operands that do not determine a common variable count.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MultilinearArithmeticError {
    /// A weighted sum has no first term to determine its variable count.
    EmptyCombination,
    /// An operand has a different number of variables from the first.
    VariableCountMismatch {
        /// The number of variables in the first polynomial.
        expected: usize,
        /// The number of variables in the first mismatched polynomial.
        actual: usize,
    },
}

impl fmt::Display for MultilinearArithmeticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCombination => {
                f.write_str("a linear combination requires at least one polynomial")
            }
            Self::VariableCountMismatch { expected, actual } => {
                write!(f, "expected {expected} variables, received {actual}")
            }
        }
    }
}

impl core::error::Error for MultilinearArithmeticError {}

/// A multilinear polynomial over `F`.
///
/// Points list coordinates in the order `[x_0, x_1, ...]`. A polynomial
/// with zero variables takes the empty point. Both evaluation methods check
/// the point length before doing any arithmetic.
pub trait MultilinearPoly<F: Field> {
    /// Returns the zero polynomial in `num_vars` variables.
    ///
    /// Has the same storage costs and failure cases as [`Self::constant`].
    fn zero(num_vars: usize) -> Option<Self>
    where
        Self: Sized,
    {
        Self::constant(num_vars, F::ZERO)
    }

    /// Returns the constant one in `num_vars` variables.
    ///
    /// Has the same storage costs and failure cases as [`Self::constant`].
    fn one(num_vars: usize) -> Option<Self>
    where
        Self: Sized,
    {
        Self::constant(num_vars, F::ONE)
    }

    /// Returns the polynomial that evaluates to `value` at every point of length `num_vars`.
    ///
    /// The dense representations allocate one table of `2^num_vars` elements
    /// and use constant scratch. Zero variables give a single entry. Returns
    /// `None` if the table length overflows or storage cannot be reserved.
    ///
    /// ```
    /// use kyet_field::{F2, Field};
    /// use kyet_polynomial::{
    ///     MultilinearCoefficientPolynomial as Coeffs,
    ///     MultilinearEvaluationPolynomial as Evals, MultilinearPoly,
    /// };
    ///
    /// let c = Coeffs::<F2>::one(2).unwrap();
    /// let e = Evals::constant(2, F2::ONE).unwrap();
    /// assert_eq!(c.coefficients(), &[F2::ONE, F2::ZERO, F2::ZERO, F2::ZERO]);
    /// assert_eq!(e.evaluations(), &[F2::ONE; 4]);
    /// assert_eq!(c.into_evaluations(), e);
    /// ```
    fn constant(num_vars: usize, value: F) -> Option<Self>
    where
        Self: Sized;

    /// Returns the number of variables.
    fn num_vars(&self) -> usize;

    /// Evaluates at a point in variable order.
    ///
    /// Returns an error if `point.len()` differs from [`Self::num_vars`].
    fn evaluate(&self, point: &[F]) -> Result<F, PointDimensionError>;

    /// Evaluates at an extension-field point using the chosen embedding of `F`.
    ///
    /// Returns an error if `point.len()` differs from [`Self::num_vars`].
    fn evaluate_ext<E: ExtensionField<F>>(&self, point: &[E]) -> Result<E, PointDimensionError>;
}

/// A multilinear polynomial stored as dense squarefree monomial coefficients.
///
/// A polynomial in `n` variables stores exactly `2^n` coefficients. Index `i`
/// represents the product of the variables whose bits are set in `i`, with
/// variable zero in the least-significant bit. Index zero is the constant
/// coefficient. A zero-variable polynomial stores a single coefficient.
///
/// For example, the four coefficients `[a, b, c, d]` represent
/// `a + b*x_0 + c*x_1 + d*x_0*x_1`. Even if `c` and `d` vanish, the
/// polynomial still takes two coordinates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MultilinearCoefficientPolynomial<F: Field> {
    coefficients: Vec<F>,
}

impl<F: Field> MultilinearCoefficientPolynomial<F> {
    /// Takes ownership of a nonempty power-of-two-length coefficient vector.
    ///
    /// Returns `None` if the length is invalid. All coefficients are retained
    /// because the table length determines the number of variables.
    pub fn from_coefficients(coefficients: Vec<F>) -> Option<Self> {
        coefficients
            .len()
            .is_power_of_two()
            .then_some(Self { coefficients })
    }

    /// Borrows the coefficients in monomial mask order.
    pub fn coefficients(&self) -> &[F] {
        &self.coefficients
    }

    /// Adds corresponding monomial coefficients, preserving the variable count.
    ///
    /// Rejects different variable counts before allocating. Uses linear time,
    /// one output table and constant scratch.
    pub fn checked_add(&self, rhs: &Self) -> Result<Self, MultilinearArithmeticError> {
        Ok(Self {
            coefficients: combine_entries(&self.coefficients, &rhs.coefficients, |a, b| a + b)?,
        })
    }

    /// Subtracts corresponding monomial coefficients, preserving the variable count.
    ///
    /// Rejects different variable counts before allocating. Uses linear time,
    /// one output table and constant scratch.
    pub fn checked_sub(&self, rhs: &Self) -> Result<Self, MultilinearArithmeticError> {
        Ok(Self {
            coefficients: combine_entries(&self.coefficients, &rhs.coefficients, |a, b| a - b)?,
        })
    }

    /// Scales all coefficients, retaining the full table even for a zero scalar.
    ///
    /// Uses linear time, one output table and constant scratch.
    pub fn scale(&self, scalar: F) -> Self {
        Self {
            coefficients: scale_entries(&self.coefficients, scalar),
        }
    }

    /// Returns the sum of the supplied `(weight, polynomial)` terms in coefficient form.
    ///
    /// The first term determines the variable count. Rejects an empty list
    /// or mismatched variable counts before allocating, even for zero weights.
    /// Reads each table once and uses one output table and constant scratch.
    pub fn linear_combination(terms: &[(F, &Self)]) -> Result<Self, MultilinearArithmeticError> {
        Ok(Self {
            coefficients: weighted_sum(terms, Self::coefficients)?,
        })
    }

    /// Converts monomial coefficients to Boolean-hypercube evaluations.
    ///
    /// At a Boolean vertex, a monomial is one exactly when all its variables
    /// are set to one. Each value is therefore the sum over subsets of the
    /// vertex's set bits.
    ///
    /// The subset zeta transform uses `O(n * 2^n)` additions and reuses the
    /// coefficient vector with constant additional scratch.
    pub fn into_evaluations(self) -> MultilinearEvaluationPolynomial<F> {
        let mut evaluations = self.coefficients;
        transform_subsets(&mut evaluations, |with, without| with + without);
        MultilinearEvaluationPolynomial { evaluations }
    }
}

impl<F: Field> MultilinearPoly<F> for MultilinearCoefficientPolynomial<F> {
    /// Stores `value` at monomial mask zero and zeros at every other mask.
    fn constant(num_vars: usize, value: F) -> Option<Self> {
        let mut coefficients = filled_table(num_vars, F::ZERO)?;
        coefficients[0] = value;
        Some(Self { coefficients })
    }

    fn num_vars(&self) -> usize {
        self.coefficients.len().ilog2() as usize
    }

    /// Uses recursive Horner evaluation with `O(n)` stack space and no heap scratch.
    fn evaluate(&self, point: &[F]) -> Result<F, PointDimensionError> {
        PointDimensionError::check(self.num_vars(), point.len())?;
        Ok(evaluate_monomials(&self.coefficients, point, |value| value))
    }

    /// Uses recursive Horner evaluation with `O(n)` stack space and no heap scratch.
    fn evaluate_ext<E: ExtensionField<F>>(&self, point: &[E]) -> Result<E, PointDimensionError> {
        PointDimensionError::check(self.num_vars(), point.len())?;
        Ok(evaluate_monomials(&self.coefficients, point, E::embed))
    }
}

/// A multilinear polynomial stored as a dense table of Boolean-hypercube evaluations.
///
/// A polynomial in `n` variables stores exactly `2^n` values. Variable `i` is
/// bit `i` of the evaluation index, with variable zero in the least-significant
/// bit. A zero-variable polynomial stores a single value.
///
/// The table determines a unique multilinear extension (MLE) to arbitrary
/// field points. For example, the table `[0, 1]` extends to `x_0`. Squaring
/// its entries leaves the same table, even though `x_0^2` can differ from
/// `x_0` away from the Boolean cube.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MultilinearEvaluationPolynomial<F: Field> {
    evaluations: Vec<F>,
}

impl<F: Field> MultilinearEvaluationPolynomial<F> {
    /// Takes ownership of a nonempty power-of-two-length evaluation vector.
    ///
    /// Returns `None` if the length is invalid.
    pub fn from_evaluations(evaluations: Vec<F>) -> Option<Self> {
        evaluations
            .len()
            .is_power_of_two()
            .then_some(Self { evaluations })
    }

    /// Borrows the evaluations in hypercube index order.
    pub fn evaluations(&self) -> &[F] {
        &self.evaluations
    }

    /// Adds values at corresponding Boolean vertices, preserving the variable count.
    ///
    /// Rejects different variable counts before allocating. Uses linear time,
    /// one output table and constant scratch.
    pub fn checked_add(&self, rhs: &Self) -> Result<Self, MultilinearArithmeticError> {
        Ok(Self {
            evaluations: combine_entries(&self.evaluations, &rhs.evaluations, |a, b| a + b)?,
        })
    }

    /// Subtracts values at corresponding Boolean vertices, preserving the variable count.
    ///
    /// Rejects different variable counts before allocating. Uses linear time,
    /// one output table and constant scratch.
    pub fn checked_sub(&self, rhs: &Self) -> Result<Self, MultilinearArithmeticError> {
        Ok(Self {
            evaluations: combine_entries(&self.evaluations, &rhs.evaluations, |a, b| a - b)?,
        })
    }

    /// Scales all evaluations, retaining the full table even for a zero scalar.
    ///
    /// Uses linear time, one output table and constant scratch.
    pub fn scale(&self, scalar: F) -> Self {
        Self {
            evaluations: scale_entries(&self.evaluations, scalar),
        }
    }

    /// Returns the sum of the supplied `(weight, polynomial)` terms in evaluation form.
    ///
    /// The first term determines the variable count. Rejects an empty list
    /// or mismatched variable counts before allocating, even for zero weights.
    /// Reads each table once and uses one output table and constant scratch.
    pub fn linear_combination(terms: &[(F, &Self)]) -> Result<Self, MultilinearArithmeticError> {
        Ok(Self {
            evaluations: weighted_sum(terms, Self::evaluations)?,
        })
    }

    /// Returns the multilinear extension of the pointwise Boolean-cube product.
    ///
    /// Returns an error before allocating if the variable counts differ.
    /// Uses one field product per vertex, one output table and constant scratch.
    /// Off the cube, the result can differ from the ordinary polynomial product.
    ///
    /// ```
    /// use kyet_field::{F2, Field, Tower2};
    /// use kyet_polynomial::{MultilinearEvaluationPolynomial, MultilinearPoly};
    ///
    /// let x = MultilinearEvaluationPolynomial::from_evaluations(vec![F2::ZERO, F2::ONE]).unwrap();
    /// let product = x.pointwise_mul(&x).unwrap();
    /// let r = Tower2::new(F2::ZERO, F2::ONE);
    /// assert_eq!(product.evaluate_ext(&[r]), Ok(r));
    /// assert_ne!(r, r.square());
    /// ```
    pub fn pointwise_mul(&self, rhs: &Self) -> Result<Self, MultilinearArithmeticError> {
        Ok(Self {
            evaluations: combine_entries(&self.evaluations, &rhs.evaluations, |a, b| a * b)?,
        })
    }

    /// Converts Boolean-hypercube evaluations to monomial coefficients.
    ///
    /// Uses subset Möbius inversion in `O(n * 2^n)` subtractions and reuses
    /// the evaluation vector with constant additional scratch.
    pub fn into_coefficients(self) -> MultilinearCoefficientPolynomial<F> {
        let mut coefficients = self.evaluations;
        transform_subsets(&mut coefficients, |with, without| with - without);
        MultilinearCoefficientPolynomial { coefficients }
    }

    /// Returns the polynomial obtained by setting `x_0` to `challenge`.
    ///
    /// The remaining variables keep their order. The first input coordinate
    /// of the result is the original `x_1`.
    ///
    /// For each output index `i`, interpolates between input entries `2 * i`
    /// (`x_0 = 0`) and `2 * i + 1` (`x_0 = 1`). If those entries are `a` and
    /// `b`, the output is `a + challenge * (b - a)`.
    ///
    /// Allocates a new table with half as many entries. Returns `None` if the
    /// polynomial has no variables.
    pub fn fold(&self, challenge: F) -> Option<Self> {
        self.fold_pairs(|a, b| bind_pair(a, b, challenge))
    }

    /// Binds variable zero in place with the same index order as [`Self::fold`].
    ///
    /// Retains the vector's capacity and uses constant scratch space. Returns
    /// `None` for a zero-variable polynomial.
    pub fn fold_in_place(&mut self, challenge: F) -> Option<()> {
        let output_len = self.evaluations.len() / 2;
        if output_len == 0 {
            return None;
        }

        // In increasing index order, each write follows its input reads and
        // leaves the pairs for later iterations intact.
        for i in 0..output_len {
            let a = self.evaluations[2 * i];
            let b = self.evaluations[2 * i + 1];
            self.evaluations[i] = bind_pair(a, b, challenge);
        }
        self.evaluations.truncate(output_len);
        Some(())
    }

    /// Binds variable zero at an extension-field challenge.
    ///
    /// Uses the same pairs as [`Self::fold`] and returns a table over `E`.
    /// Only the half-length output is allocated. Returns `None` for a
    /// zero-variable polynomial.
    pub fn fold_ext<E: ExtensionField<F>>(
        &self,
        challenge: E,
    ) -> Option<MultilinearEvaluationPolynomial<E>> {
        self.fold_pairs(|a, b| E::embed(a) + challenge.mul_base(b - a))
    }

    /// Sums the stored values over the Boolean hypercube.
    pub fn sum_over_hypercube(&self) -> F {
        self.evaluations.iter().copied().fold(F::ZERO, |a, b| a + b)
    }

    /// Builds the smaller table by applying `bind` to each adjacent pair.
    fn fold_pairs<E: Field>(
        &self,
        mut bind: impl FnMut(F, F) -> E,
    ) -> Option<MultilinearEvaluationPolynomial<E>> {
        if self.evaluations.len() == 1 {
            return None;
        }

        // The table length is a power of two and is at least two here.
        let (pairs, _) = self.evaluations.as_chunks::<2>();
        let evaluations = pairs.iter().map(|&[a, b]| bind(a, b)).collect();
        Some(MultilinearEvaluationPolynomial { evaluations })
    }

    /// Evaluates the remaining coordinates in the buffer from the first fold.
    fn finish_evaluation(mut self, point: &[F]) -> F {
        for &challenge in point {
            self.fold_in_place(challenge)
                .expect("a remaining coordinate implies a remaining variable");
        }
        self.evaluations[0]
    }
}

impl<F: Field> MultilinearPoly<F> for MultilinearEvaluationPolynomial<F> {
    /// Stores `value` at every Boolean vertex.
    fn constant(num_vars: usize, value: F) -> Option<Self> {
        Some(Self {
            evaluations: filled_table(num_vars, value)?,
        })
    }

    fn num_vars(&self) -> usize {
        self.evaluations.len().ilog2() as usize
    }

    /// Evaluates using a half-length scratch table and folds it in place.
    /// A zero-variable evaluation returns the sole value directly.
    fn evaluate(&self, point: &[F]) -> Result<F, PointDimensionError> {
        PointDimensionError::check(self.num_vars(), point.len())?;
        let Some((&first, remaining)) = point.split_first() else {
            return Ok(self.evaluations[0]);
        };

        let folded = self
            .fold(first)
            .expect("a nonempty validated point implies a nonconstant table");
        Ok(folded.finish_evaluation(remaining))
    }

    /// Evaluates using a half-length extension-field scratch table and folds it
    /// in place. A zero-variable evaluation embeds the sole value directly.
    fn evaluate_ext<E: ExtensionField<F>>(&self, point: &[E]) -> Result<E, PointDimensionError> {
        PointDimensionError::check(self.num_vars(), point.len())?;
        let Some((&first, remaining)) = point.split_first() else {
            return Ok(E::embed(self.evaluations[0]));
        };

        let folded = self
            .fold_ext(first)
            .expect("a nonempty validated point implies a nonconstant table");
        Ok(folded.finish_evaluation(remaining))
    }
}

fn filled_table<F: Field>(num_vars: usize, value: F) -> Option<Vec<F>> {
    let len = 1usize.checked_shl(num_vars.try_into().ok()?)?;
    let mut entries = Vec::new();
    entries.try_reserve_exact(len).ok()?;
    entries.resize(len, value);
    Some(entries)
}

// Dense tables have nonzero power-of-two lengths. Report mismatches in variables.
fn check_table_lengths(expected: usize, actual: usize) -> Result<(), MultilinearArithmeticError> {
    if expected != actual {
        return Err(MultilinearArithmeticError::VariableCountMismatch {
            expected: expected.ilog2() as usize,
            actual: actual.ilog2() as usize,
        });
    }
    Ok(())
}

fn combine_entries<F: Field>(
    left: &[F],
    right: &[F],
    op: impl Fn(F, F) -> F,
) -> Result<Vec<F>, MultilinearArithmeticError> {
    check_table_lengths(left.len(), right.len())?;
    Ok(left.iter().zip(right).map(|(&a, &b)| op(a, b)).collect())
}

fn scale_entries<F: Field>(entries: &[F], scalar: F) -> Vec<F> {
    entries.iter().map(|&entry| entry * scalar).collect()
}

/// Borrows each polynomial's native table without collecting a list of slices.
fn weighted_sum<F: Field, P>(
    terms: &[(F, &P)],
    entries: impl Fn(&P) -> &[F],
) -> Result<Vec<F>, MultilinearArithmeticError> {
    let (&(weight, first), rest) = terms
        .split_first()
        .ok_or(MultilinearArithmeticError::EmptyCombination)?;
    let first = entries(first);
    for &(_, polynomial) in rest {
        check_table_lengths(first.len(), entries(polynomial).len())?;
    }

    let mut sum = scale_entries(first, weight);
    for &(weight, polynomial) in rest {
        for (slot, &entry) in sum.iter_mut().zip(entries(polynomial)) {
            *slot += weight * entry;
        }
    }
    Ok(sum)
}

fn bind_pair<F: Field>(a: F, b: F, challenge: F) -> F {
    a + challenge * (b - a)
}

fn evaluate_monomials<F: Field, E: Field>(
    coefficients: &[F],
    point: &[E],
    embed: impl Fn(F) -> E + Copy,
) -> E {
    let Some((&last, remaining)) = point.split_last() else {
        return embed(coefficients[0]);
    };

    // The halves differ in the bit for x_{n-1}. Their local indices retain
    // the same lower bits and therefore use the same remaining coordinates.
    let (without_last, with_last) = coefficients.split_at(coefficients.len() / 2);
    evaluate_monomials(without_last, remaining, embed)
        + last * evaluate_monomials(with_last, remaining, embed)
}

/// Converts coefficients to cube values with addition, or back with subtraction.
fn transform_subsets<F: Field>(table: &mut [F], combine: impl Fn(F, F) -> F) {
    // TODO: Vectorize or parallelize the independent pairs within each bit pass.
    for bit in 0..table.len().ilog2() {
        let half = 1 << bit;
        for block in table.chunks_exact_mut(2 * half) {
            let (without, with) = block.split_at_mut(half);
            for (&lower, upper) in without.iter().zip(with) {
                *upper = combine(*upper, lower);
            }
        }
    }
}
