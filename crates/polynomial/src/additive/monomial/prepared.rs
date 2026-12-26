//! General-direction Taylor expansion with factored geometric diagonals.

use super::{AdditiveNtt, AdditiveNttError, xor};
use alloc::vec::Vec;
use kyet_field::BinaryField;

/// A borrowed plan with reusable monomial and novel basis conversions.
///
/// Created with [`AdditiveNtt::prepare_monomial`]. Both directions keep all
/// entries, including trailing zeros. Each call uses constant scratch without
/// allocating. The public directions determine which power tables are stored.
/// Field operations can be variable-time.
///
/// ```
/// use kyet_field::{Binary64 as F, Field};
/// use kyet_polynomial::AdditiveNtt;
///
/// let x = F::from_bits(2).unwrap();
/// let plan = AdditiveNtt::new(&[F::ONE, x], x.square()).unwrap();
/// let converter = plan.prepare_monomial();
/// let mut p = [F::ZERO, F::ZERO, F::ONE, F::ZERO]; // X²
/// converter.monomial_to_novel(&mut p).unwrap();
/// plan.forward(&mut p).unwrap();
/// for (i, &y) in p.iter().enumerate() {
///     assert_eq!(y, plan.point(i).unwrap().square());
/// }
/// plan.inverse(&mut p).unwrap();
/// converter.novel_to_monomial(&mut p).unwrap();
/// assert_eq!(p, [F::ZERO, F::ZERO, F::ONE, F::ZERO]);
/// ```
pub struct PreparedMonomialConversion<'a, F> {
    plan: &'a AdditiveNtt<F>,
    stages: Vec<[Diagonal<F>; 2]>,
}

impl<F: BinaryField> AdditiveNtt<F> {
    /// Prepares [Gao–Mateer] Taylor expansion on the plan's public directions.
    ///
    /// For general directions the two sets of power tables take `O(√n)`
    /// additional field elements and `O(log n)` descriptors for n points.
    /// Setup takes `O(√n + log n)` field operations with no new inversions.
    /// On Cantor chains the converter borrows the existing dyadic expansion
    /// and allocates nothing. The affine shift does not affect conversion.
    ///
    /// [Gao–Mateer]: https://www.math.clemson.edu/~sgao/papers/GM10.pdf#page=3
    pub fn prepare_monomial(&self) -> PreparedMonomialConversion<'_, F> {
        let mut stages = Vec::with_capacity(self.divisors.len());
        let (mut prev, mut prev_inv) = (F::ONE, F::ONE);
        for (i, divisor) in self.divisors.iter().enumerate() {
            // At stage i > 0 the current variable is w_(i-1)² + w_(i-1)
            // = s_i / D_(i-1)², where D_j = s_j(beta_j). Its value on
            // beta_i normalizes it to w_i. The first variable is X.
            let d = divisor.d * prev_inv.square();
            let inverse = divisor.inv * prev.square();
            let n = self.size() >> i;
            stages.push([Diagonal::new(d, n), Diagonal::new(inverse, n)]);
            (prev, prev_inv) = (divisor.d, divisor.inv);
        }
        PreparedMonomialConversion { plan: self, stages }
    }
}

impl<F: BinaryField> PreparedMonomialConversion<'_, F> {
    /// Converts ascending monomial coefficients to normalized novel coefficients.
    ///
    /// Requires exactly the borrowed plan's `size()` elements. A length
    /// mismatch leaves the slice unchanged. For general directions, uses
    /// `O(n log n)` multiplications and `O(n log² n)` additions in place.
    pub fn monomial_to_novel(&self, values: &mut [F]) -> Result<(), AdditiveNttError> {
        self.run::<false>(values)
    }

    /// Converts normalized novel coefficients back to ascending monomials.
    ///
    /// Preserves the length. The input length, error behavior and cost
    /// are the same as for [`Self::monomial_to_novel`].
    pub fn novel_to_monomial(&self, values: &mut [F]) -> Result<(), AdditiveNttError> {
        self.run::<true>(values)
    }

    fn run<const INV: bool>(&self, values: &mut [F]) -> Result<(), AdditiveNttError> {
        let m = self.stages.len();
        if m == 0 {
            return self.plan.change_basis::<INV>(values);
        }
        self.plan.check(values, 1)?;
        for step in 0..m {
            let i = if INV { m - 1 - step } else { step };
            let [forward, inverse] = &self.stages[i];
            let count = m - 1 - i;
            let groups = count.div_ceil(2);
            if !INV {
                forward.apply(values, 1 << i);
            }
            // Each Taylor expansion peels one normalized low bit. Its
            // linear remainders form 2^i interleaved columns on entry.
            for j in 0..groups {
                let k = 2 * if INV { j } else { groups - 1 - j };
                let stride = 1 << (i + k);
                if k + 1 == count {
                    split::<INV, _>(values, stride);
                } else {
                    double::<INV, _>(values, stride);
                }
            }
            if INV {
                inverse.apply(values, 1 << i);
            }
        }
        Ok(())
    }
}

struct Diagonal<F> {
    low: Vec<F>,
    high: Vec<F>,
}

// Return d^0 through d^(n-1), plus d^n for the next table.
fn powers<F: BinaryField>(d: F, n: usize) -> (Vec<F>, F) {
    let mut row = Vec::with_capacity(n);
    row.push(F::ONE);
    let mut factor = d;
    while row.len() < n {
        for j in 0..row.len() {
            row.push(row[j].mul_by_constant(factor));
        }
        factor = factor.square();
    }
    (row, factor)
}

impl<F: BinaryField> Diagonal<F> {
    fn new(d: F, n: usize) -> Self {
        if d.is_one() {
            return Self {
                low: Vec::new(),
                high: Vec::new(),
            };
        }
        // d^j = d^(j mod b) * (d^b)^floor(j/b). Store short rows whole.
        let b = if n <= 16 {
            n
        } else {
            1 << n.ilog2().div_ceil(2)
        };
        let (low, next) = powers(d, b);
        let high = if b == n {
            Vec::new()
        } else {
            powers(next, n / b).0
        };
        Self { low, high }
    }

    fn apply(&self, values: &mut [F], stride: usize) {
        if self.low.is_empty() {
            return;
        }
        let (first, rows) = values.split_at_mut(self.low.len() * stride);
        self.scale::<false>(first, stride, F::ONE);
        for (&upper, row) in self
            .high
            .iter()
            .skip(1)
            .zip(rows.chunks_exact_mut(first.len()))
        {
            self.scale::<true>(row, stride, upper);
        }
    }

    #[inline]
    fn scale<const WEIGHTED: bool>(&self, row: &mut [F], stride: usize, upper: F) {
        let start = usize::from(!WEIGHTED);
        let factors = self.low[start..].iter().map(|&t| {
            if WEIGHTED {
                t.mul_by_constant(upper)
            } else {
                t
            }
        });
        let row = &mut row[start * stride..];
        if stride == 1 {
            for (x, t) in row.iter_mut().zip(factors) {
                *x *= t;
            }
        } else {
            for (column, t) in row.chunks_exact_mut(stride).zip(factors) {
                if F::HAS_SPECIALIZED_MUL_PAIR {
                    // The stride is a power of two greater than one.
                    for pair in column.as_chunks_mut::<2>().0 {
                        *pair = F::mul_pair(*pair, t);
                    }
                } else {
                    for x in column {
                        *x = x.mul_by_constant(t);
                    }
                }
            }
        }
    }
}

// One divide by a power of Y² + Y. The sole unpaired split, if any,
// spans the whole table, and the first quarter stays unchanged.
fn split<const INV: bool, F: BinaryField>(values: &mut [F], stride: usize) {
    let (_, v) = values.split_at_mut(stride);
    let (a, v) = v.split_at_mut(stride);
    let (b, c) = v.split_at_mut(stride);
    if !INV {
        xor(b, c);
    }
    xor(a, b);
    if INV {
        xor(b, c);
    }
}

// Consecutive Taylor splits touch three bits. Fuse their overlapping
// updates while the seven active coefficients reside in registers.
#[inline(always)]
fn next_two<const INV: bool, F: BinaryField>([a, b, c, d, e, f, g]: [&mut F; 7]) {
    if INV {
        *a += *b;
        *b += *c;
        *e += *f;
        *f += *g;
        *b += *d;
        *c += *e;
        *d += *f;
        *e += *g;
    } else {
        *d += *f;
        *e += *g;
        *b += *d;
        *c += *e;
        *b += *c;
        *a += *b;
        *f += *g;
        *e += *f;
    }
}

fn double<const INV: bool, F: BinaryField>(values: &mut [F], stride: usize) {
    if stride == 1 {
        for [_, a, b, c, d, e, f, g] in values.as_chunks_mut::<8>().0 {
            next_two::<INV, _>([a, b, c, d, e, f, g]);
        }
    } else {
        for v in values.chunks_exact_mut(8 * stride) {
            let (_, v) = v.split_at_mut(stride);
            let (a, v) = v.split_at_mut(stride);
            let (b, v) = v.split_at_mut(stride);
            let (c, v) = v.split_at_mut(stride);
            let (d, v) = v.split_at_mut(stride);
            let (e, v) = v.split_at_mut(stride);
            let (f, g) = v.split_at_mut(stride);
            for ((((((a, b), c), d), e), f), g) in
                a.iter_mut().zip(b).zip(c).zip(d).zip(e).zip(f).zip(g)
            {
                next_two::<INV, _>([a, b, c, d, e, f, g]);
            }
        }
    }
}
