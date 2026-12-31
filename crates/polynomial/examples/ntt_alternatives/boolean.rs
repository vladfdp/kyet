//! Substitute affine forms into a multilinear polynomial modulo Z_i² = Z_i,
//! then evaluate its square-free monomials with a subset zeta transform.

use kyet_field::{Binary64, Binary128, BinaryField};

/// Images of the public shift and directions in the normalized basis.
pub struct Boolean<F> {
    // At level i, row j stores w_i(shift + sum bits(j)_k * basis[i+1+k]).
    rows: Vec<Vec<F>>,
    images: Vec<Vec<F>>,
}

macro_rules! cantor {
    ($field:ty) => {
        impl Boolean<$field> {
            /// Precomputes the affine forms for a Cantor domain of 2^log_n points.
            ///
            /// Panics for an unaddressable domain. Stores all 2^log_n − 1 offsets.
            pub fn new(log_n: usize, shift: $field) -> Self {
                Self::from_basis(&<$field>::CANTOR_BASIS[..log_n], shift)
            }
        }
    };
}

cantor!(Binary64);
cantor!(Binary128);

#[inline(always)]
fn add_scaled<F: BinaryField>(a: &mut [F], b: &[F], t: F) {
    for (a, &b) in a.iter_mut().zip(b) {
        *a += b.mul_by_constant(t);
    }
}

impl<F: BinaryField> Boolean<F> {
    /// Precomputes all affine forms for independent ordered directions.
    ///
    /// Panics on dependent directions or unaddressable domains.
    pub fn from_basis(basis: &[F], mut origin: F) -> Self {
        assert!(basis.len() < usize::BITS as usize);
        let mut rows = Vec::new();
        let mut images = Vec::new();
        let mut u = basis.to_vec();
        for i in 0..u.len() {
            let d = u[i];
            let inv = d.try_inverse().expect("independent directions");
            let mut row = Vec::with_capacity(1 << (u.len() - 1 - i));
            row.push(origin * inv);
            let mut terms = Vec::new();
            for v in &mut u[i + 1..] {
                let t = *v * inv;
                terms.push(t);
                for j in 0..row.len() {
                    row.push(row[j] + t);
                }
                *v *= *v + d;
            }
            rows.push(row);
            images.push(terms);
            origin *= origin + d;
        }
        Self { rows, images }
    }

    /// Evaluates normalized coefficients in point order using two-variable groups.
    ///
    /// Requires exactly 2^m elements. No scratch allocation.
    pub fn forward(&self, values: &mut [F]) {
        self.forward_batch(values, 1)
    }

    /// Evaluates interleaved columns in place using two-variable groups.
    ///
    /// Requires exactly 2^m × width elements and a positive width.
    pub fn forward_batch(&self, values: &mut [F], width: usize) {
        self.pairs::<false, false>(values, width)
    }

    /// Recovers normalized coefficients by undoing the substitution and zeta steps.
    pub fn inverse(&self, values: &mut [F]) {
        self.pairs::<true, false>(values, 1)
    }

    /// Uses paired common-factor products and h·(q+d) + l·d in the second form.
    pub fn packed<const INV: bool>(&self, values: &mut [F], width: usize) {
        self.pairs::<INV, true>(values, width)
    }

    // A group of two variables has the substitutions
    // y1 = t + z1, y0 = l + z0 + h*z1. After y1 substitution the coefficients
    // are (p,q,c,d). The coefficient of z1 becomes c + h*q + (l+h)*d,
    // where the h*d term uses idempotence. Then take the two-bit zeta sum.
    #[inline(always)]
    fn line<const INV: bool, const PACKED: bool>([a, b, c, d]: &mut [F; 4], [t, l, r, h]: [F; 4]) {
        if INV {
            *d += *b;
            *c += *a;
            *d += *c;
            *b += *a;
        }
        if !INV {
            if PACKED {
                let [x, y] = F::mul_pair([*c, *d], t);
                *a += x;
                *b += y;
            } else {
                *a += c.mul_by_constant(t);
                *b += d.mul_by_constant(t);
            }
        }
        if PACKED {
            let [x, y] = F::mul_pair([*b, *d], l);
            *a += x;
            *c += y + (*b + *d).mul_by_constant(h);
        } else {
            *a += b.mul_by_constant(l);
            *c += b.mul_by_constant(h) + d.mul_by_constant(r);
        }
        if INV {
            if PACKED {
                let [x, y] = F::mul_pair([*c, *d], t);
                *a += x;
                *b += y;
            } else {
                *a += c.mul_by_constant(t);
                *b += d.mul_by_constant(t);
            }
        } else {
            *b += *a;
            *d += *c;
            *c += *a;
            *d += *b;
        }
    }

    fn two<const INV: bool, const PACKED: bool>(&self, values: &mut [F], i: usize, width: usize) {
        let t = &self.rows[i + 1];
        let lr = self.rows[i].as_chunks::<2>().0;
        let h = self.images[i][0];
        let stride = width << i;
        if stride == 1 {
            for ((line, &t), &[l, r]) in values.as_chunks_mut::<4>().0.iter_mut().zip(t).zip(lr) {
                Self::line::<INV, PACKED>(line, [t, l, r, h]);
            }
        } else {
            for ((v, &t), &[l, r]) in values.chunks_exact_mut(4 * stride).zip(t).zip(lr) {
                let (a, v) = v.split_at_mut(stride);
                let (b, v) = v.split_at_mut(stride);
                let (c, d) = v.split_at_mut(stride);
                for (((a, b), c), d) in a.iter_mut().zip(b).zip(c).zip(d) {
                    let mut line = [*a, *b, *c, *d];
                    Self::line::<INV, PACKED>(&mut line, [t, l, r, h]);
                    [*a, *b, *c, *d] = line;
                }
            }
        }
    }

    fn pairs<const INV: bool, const PACKED: bool>(&self, values: &mut [F], width: usize) {
        let m = self.rows.len();
        assert!(width != 0 && Some(values.len()) == (1usize << m).checked_mul(width));
        let top = |values: &mut [F]| {
            let (a, b) = values.split_at_mut(values.len() / 2);
            let t = self.rows[m - 1][0];
            for (a, b) in a.iter_mut().zip(b) {
                if INV {
                    *b += *a;
                }
                *a += b.mul_by_constant(t);
                if !INV {
                    *b += *a;
                }
            }
        };
        if !INV && m % 2 == 1 {
            top(values);
        }
        for step in 0..m / 2 {
            let i = if INV { step } else { m / 2 - 1 - step };
            self.two::<INV, PACKED>(values, 2 * i, width);
        }
        if INV && m % 2 == 1 {
            top(values);
        }
    }

    // For multilinear B, the coefficient of z^S in z_j B for j in S
    // is B[S] + B[S minus j]. The first summand is folded into row[p].
    // Both updates read only the still unchanged upper halves.
    fn substitute(&self, values: &mut [F], i: usize, end: usize) {
        let step = 1 << i;
        let select = (1 << (end - i - 1)) - 1;
        for (p, &t) in self.rows[i].iter().enumerate() {
            let (earlier, v) = values.split_at_mut(p * 2 * step);
            let (a, rest) = v.split_at_mut(step);
            if !t.is_zero() {
                add_scaled(a, &rest[..step], t);
            }
            let mut bits = p & select;
            while bits != 0 {
                let k = bits.trailing_zeros() as usize;
                let start = ((p ^ (1 << k)) * 2 + 1) * step;
                add_scaled(a, &earlier[start..start + step], self.images[i][k]);
                bits &= bits - 1;
            }
        }
    }

    // The Boolean subset zeta transform is its own inverse in characteristic two.
    fn zeta(values: &mut [F], start: usize, end: usize) {
        for i in start..end {
            for v in values.chunks_exact_mut(2 << i) {
                let (a, b) = v.split_at_mut(1 << i);
                for (a, b) in a.iter().zip(b) {
                    *b += *a;
                }
            }
        }
    }

    /// Converts grouped variables to multilinear coefficients, then applies subset zeta.
    ///
    /// The group size must be positive. Taking all m variables together
    /// leaves an explicit multilinear polynomial before any evaluation.
    pub fn grouped<const INV: bool>(&self, values: &mut [F], group: usize) {
        let m = self.rows.len();
        assert!(group > 0 && values.len() == 1 << m);
        let groups = m.div_ceil(group);
        for step in 0..groups {
            let g = if INV { step } else { groups - 1 - step };
            let start = g * group;
            let end = m.min(start.saturating_add(group));
            if INV {
                Self::zeta(values, start, end);
            }
            for j in 0..end - start {
                let i = if INV { start + j } else { end - 1 - j };
                self.substitute(values, i, end);
            }
            if !INV {
                Self::zeta(values, start, end);
            }
        }
    }
}
