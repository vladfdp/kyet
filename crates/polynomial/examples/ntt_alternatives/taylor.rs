//! Gao–Mateer general-direction radix conversion for monomial input.
//!
//! The variable at stage i is the normalized w_i(X), so the output order
//! and coefficient scales agree with the ordinary kyet novel basis.

use kyet_field::BinaryField;
use kyet_polynomial::AdditiveNtt;

/// Public diagonal factors for both directions of the radix conversion.
pub(super) struct Taylor<F> {
    stages: Vec<Powers<F>>,
}

struct Powers<F> {
    forward: Diagonal<F>,
    inverse: Diagonal<F>,
}

struct Diagonal<F> {
    low: Vec<F>,
    high: Vec<F>,
}

impl<F: BinaryField> Diagonal<F> {
    fn new(d: F, n: usize, compact: bool) -> Self {
        if compact && n > 16 && !d.is_one() {
            let b = n.ilog2().div_ceil(2);
            return Self {
                low: powers(d, 1 << b),
                high: powers(d.frobenius(b as usize), n >> b),
            };
        }
        Self {
            low: powers(d, n),
            high: Vec::new(),
        }
    }

    fn apply(&self, values: &mut [F], stride: usize) {
        if self.high.is_empty() {
            return scale(values, stride, &self.low);
        }
        let width = self.low.len() * stride;
        let (first, rows) = values.split_at_mut(width);
        scale(first, stride, &self.low);
        for (&upper, row) in self.high[1..].iter().zip(rows.chunks_exact_mut(width)) {
            if stride == 1 {
                for (x, &t) in row.iter_mut().zip(&self.low) {
                    *x *= upper * t;
                }
            } else {
                for (chunk, &t) in row.chunks_exact_mut(stride).zip(&self.low) {
                    let factor = upper.mul_by_constant(t);
                    if F::HAS_SPECIALIZED_MUL_PAIR {
                        for pair in chunk.as_chunks_mut::<2>().0 {
                            *pair = F::mul_pair(*pair, factor);
                        }
                    } else {
                        for x in chunk {
                            *x = x.mul_by_constant(factor);
                        }
                    }
                }
            }
        }
    }
}

fn powers<F: BinaryField>(d: F, n: usize) -> Vec<F> {
    if d.is_one() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(n);
    out.push(F::ONE);
    // Expand by doubling. Within one round every product has the same factor.
    let mut factor = d;
    while out.len() < n {
        for j in 0..out.len() {
            out.push(out[j].mul_by_constant(factor));
        }
        factor = factor.square();
    }
    out
}

#[inline]
fn xor<F: BinaryField>(a: &mut [F], b: &[F]) {
    for (x, &y) in a.iter_mut().zip(b) {
        *x += y;
    }
}

fn scale<F: BinaryField>(values: &mut [F], stride: usize, powers: &[F]) {
    if powers.is_empty() {
        return;
    }
    if stride == 1 {
        for (x, &t) in values[1..].iter_mut().zip(&powers[1..]) {
            *x *= t;
        }
    } else {
        for (chunk, &t) in values[stride..].chunks_exact_mut(stride).zip(&powers[1..]) {
            if F::HAS_SPECIALIZED_MUL_PAIR {
                for pair in chunk.as_chunks_mut::<2>().0 {
                    *pair = F::mul_pair(*pair, t);
                }
            } else {
                for x in chunk {
                    *x = x.mul_by_constant(t);
                }
            }
        }
    }
}

// One divide by (Y²+Y)^(h/2), across all interleaved columns.
// The high half is split into its two quarters. Correct the lower one
// with the upper one before updating the remainder.
#[inline]
fn split<const INV: bool, F: BinaryField>(values: &mut [F], h: usize) {
    for v in values.chunks_exact_mut(2 * h) {
        let (_, v) = v.split_at_mut(h / 2);
        let (remainder, quotient) = v.split_at_mut(h / 2);
        let (lo, hi) = quotient.split_at_mut(h / 2);
        if !INV {
            xor(lo, hi);
        }
        xor(remainder, lo);
        if INV {
            xor(lo, hi);
        }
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

// Gather one column across 16 equal slices. Grouping a third split
// cuts the number of passes further, at the cost of 16 live coefficients.
#[allow(
    clippy::needless_range_loop,
    reason = "i selects a column through all 16 rows"
)]
fn triple<const INV: bool, F: BinaryField>(values: &mut [F], stride: usize) {
    for chunk in values.chunks_exact_mut(16 * stride) {
        let mut cols = chunk.chunks_exact_mut(stride);
        let rows: [&mut [F]; 16] = core::array::from_fn(|_| cols.next().unwrap());
        for i in 0..stride {
            let mut line: [F; 16] = core::array::from_fn(|j| rows[j][i]);
            split::<INV, _>(&mut line, if INV { 2 } else { 8 });
            split::<INV, _>(&mut line, 4);
            split::<INV, _>(&mut line, if INV { 8 } else { 2 });
            for j in 1..16 {
                rows[j][i] = line[j];
            }
        }
    }
}

impl<F: BinaryField> Taylor<F> {
    /// Prepares the variable changes for the directions of the given domain.
    ///
    /// The shift affects only subsequent evaluation. Uses fewer than 4n
    /// words for both directions and omits every identity scaling.
    /// The compact option factors long diagonals into two power tables.
    pub(super) fn new(domain: &AdditiveNtt<F>, compact: bool) -> Self {
        let mut u = domain.basis().to_vec();
        let mut stages = Vec::new();
        for i in 0..u.len() {
            let d = u[i];
            let inv = d.try_inverse().expect("independent directions");
            let n = domain.size() >> i;
            stages.push(Powers {
                forward: Diagonal::new(d, n, compact),
                inverse: Diagonal::new(inv, n, compact),
            });
            for b in &mut u[i + 1..] {
                let w = *b * inv;
                *b = w.square() + w;
            }
        }
        Self { stages }
    }

    /// Converts monomials to normalized coefficients or reverses the conversion.
    ///
    /// Works in place on exactly 2^m field words without scratch allocation.
    /// FUSE selects how many adjacent splits share one pass (1, 2 or 3).
    pub(super) fn convert<const INV: bool, const FUSE: usize>(&self, values: &mut [F]) {
        let m = self.stages.len();
        assert_eq!(values.len(), 1 << m);
        assert!(matches!(FUSE, 1..=3));
        for step in 0..m {
            let i = if INV { m - 1 - step } else { step };
            let stage = &self.stages[i];
            let count = m - 1 - i;
            if !INV {
                stage.forward.apply(values, 1 << i);
            }
            let groups = count.div_ceil(FUSE);
            for j in 0..groups {
                let idx = if INV { j } else { groups - 1 - j };
                let start = idx * FUSE;
                let stride = 1 << (i + start);
                match (count - start).min(FUSE) {
                    1 => split::<INV, _>(values, 2 * stride),
                    2 => double::<INV, _>(values, stride),
                    3 => triple::<INV, _>(values, stride),
                    _ => unreachable!(),
                }
            }
            if INV {
                stage.inverse.apply(values, 1 << i);
            }
        }
    }
}
