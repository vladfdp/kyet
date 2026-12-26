//! Evaluate additive cosets through a multiplicative Fourier transform on
//! the nonzero elements of a complete subfield, plus the value at zero.

use kyet_field::{BinaryField, Field};
use kyet_polynomial::AdditiveNtt;

#[derive(Clone, Copy, PartialEq)]
pub enum Method {
    Direct,
    Rader,
    Cyclic,
    Translated,
}

// Karatsuba multiplication with an explicit full-length destination,
// including its one trailing zero. The scratch recurrence is S(n)=2n+S(n/2).
fn product<F: Field>(a: &[F], b: &[F], out: &mut [F], scratch: &mut [F], cut: usize) {
    let n = a.len();
    if n <= cut {
        out.fill(F::ZERO);
        for (i, &x) in a.iter().enumerate() {
            for (dst, &y) in out[i..].iter_mut().zip(b) {
                *dst += x * y;
            }
        }
        return;
    }
    let h = n / 2;
    let (a0, a1) = a.split_at(h);
    let (b0, b1) = b.split_at(h);
    let (lo, hi) = out.split_at_mut(n);
    product(a0, b0, lo, scratch, cut);
    product(a1, b1, hi, scratch, cut);
    let (x, scratch) = scratch.split_at_mut(h);
    let (y, scratch) = scratch.split_at_mut(h);
    let (mid, work) = scratch.split_at_mut(n);
    for j in 0..h {
        x[j] = a0[j] + a1[j];
        y[j] = b0[j] + b1[j];
    }
    product(x, y, mid, work, cut);
    for i in 0..n {
        mid[i] += lo[i] + hi[i];
    }
    for (dst, &v) in out[h..].iter_mut().zip(mid.iter()) {
        *dst += v;
    }
}

// In F[X]/(X^(2h)+1), the diagonal products are multiplied by 1+X^h.
// Their high halves can be folded before assembly. Only the sum product
// needs a full polynomial multiplication at the child level.
fn cyclic<F: Field>(a: &[F], b: &[F], out: &mut [F], scratch: &mut [F], cut: usize) {
    let n = a.len();
    if n <= cut {
        out.fill(F::ZERO);
        for (i, &v) in a.iter().enumerate() {
            let (left, right) = out.split_at_mut(i);
            for (dst, &x) in right.iter_mut().chain(left).zip(b) {
                *dst += v * x;
            }
        }
        return;
    }
    let h = n / 2;
    let (a0, a1) = a.split_at(h);
    let (b0, b1) = b.split_at(h);
    let (lo, hi) = out.split_at_mut(h);
    cyclic(a0, b0, lo, scratch, cut);
    cyclic(a1, b1, hi, scratch, cut);
    let (x, scratch) = scratch.split_at_mut(h);
    let (y, scratch) = scratch.split_at_mut(h);
    let (sum, work) = scratch.split_at_mut(n);
    for i in 0..h {
        x[i] = a0[i] + a1[i];
        y[i] = b0[i] + b1[i];
    }
    product(x, y, sum, work, cut);
    for i in 0..h {
        let diag = lo[i] + hi[i];
        lo[i] = diag + sum[i + h];
        hi[i] = diag + sum[i];
    }
}

// The substitution X = 1 + Y turns X^m + 1 into Y^m for a power of
// two m. This subset sum is its own inverse in characteristic two.
fn translate_one<F: Field>(words: &mut [F]) {
    let mut h = 1;
    while h < words.len() {
        for block in words.chunks_exact_mut(2 * h) {
            let (lo, hi) = block.split_at_mut(h);
            for (x, y) in lo.iter_mut().zip(hi) {
                *x += *y;
            }
        }
        h *= 2;
    }
}

// Compute only coefficients below degree n. The bottom product has
// length n, the cross terms need h coefficients and the top drops out.
fn truncated<F: Field>(a: &[F], b: &[F], out: &mut [F], scratch: &mut [F], cut: usize) {
    let n = out.len();
    if n <= cut {
        out.fill(F::ZERO);
        for (i, &x) in a.iter().enumerate() {
            for (dst, &y) in out[i..].iter_mut().zip(b) {
                *dst += x * y;
            }
        }
        return;
    }
    let h = n / 2;
    let (a0, a1) = a.split_at(h);
    let (b0, b1) = b.split_at(h);
    product(a0, b0, out, scratch, cut);
    let (mid, work) = scratch.split_at_mut(h);
    for (x, y) in [(a0, b1), (a1, b0)] {
        truncated(x, y, mid, work, cut);
        for (dst, &add) in out[h..].iter_mut().zip(mid.iter()) {
            *dst += add;
        }
    }
}

/// A prime factor of 2^d−1. For the supported dimensions, p−1 is a power of two.
struct Axis<F> {
    p: usize,
    method: Method,
    table: Vec<F>,
    order: Vec<usize>,
    cut: usize,
}

impl<F: BinaryField> Axis<F> {
    fn new(p: usize, root: F, method: Method, cut: usize) -> Self {
        let m = p - 1;
        let mut powers = vec![F::ONE; p];
        for i in 1..p {
            powers[i] = powers[i - 1] * root;
        }
        assert_eq!(powers[m] * root, F::ONE);
        assert!(powers[1..].iter().all(|x| !x.is_one()));
        if method == Method::Direct || p <= cut {
            let mut table = Vec::with_capacity(m * m);
            for i in 1..p {
                for j in 1..p {
                    table.push(powers[i * j % p]);
                }
            }
            return Self {
                p,
                method: Method::Direct,
                table,
                order: vec![],
                cut,
            };
        }
        // In the cyclic group of order 2^k, a generator has nontrivial
        // (2^(k−1))-th power. Here p is one of 3, 5, 17 and 257.
        let g = (2..p)
            .find(|&v| (0..m / 2).fold(1, |x, _| x * v % p) != 1)
            .unwrap();
        let mut order = vec![1; m];
        for i in 1..m {
            order[i] = order[i - 1] * g % p;
        }
        let mut table: Vec<_> = order.iter().map(|&j| powers[j]).collect();
        if method == Method::Translated {
            translate_one(&mut table);
        }
        Self {
            p,
            method,
            table,
            order,
            cut,
        }
    }

    fn run(&self, line: &mut [F], scratch: &mut [F]) {
        let m = self.p - 1;
        let at_zero = line[0];
        let first = line.iter().copied().fold(F::ZERO, |a, b| a + b);
        let (input, scratch) = scratch.split_at_mut(m);
        if self.method == Method::Direct {
            input.copy_from_slice(&line[1..]);
            for (dst, row) in line[1..].iter_mut().zip(self.table.chunks_exact(m)) {
                let mut sum = at_zero;
                for (&v, &factor) in input.iter().zip(row) {
                    sum += v * factor;
                }
                *dst = sum;
            }
        } else {
            for (i, word) in input.iter_mut().enumerate() {
                *word = line[self.order[(m - i) % m]];
            }
            let (conv, work) = scratch.split_at_mut(2 * m);
            if matches!(self.method, Method::Cyclic | Method::Translated) {
                if self.method == Method::Cyclic {
                    cyclic(input, &self.table, &mut conv[..m], work, self.cut);
                } else {
                    translate_one(input);
                    truncated(input, &self.table, &mut conv[..m], work, self.cut);
                    translate_one(&mut conv[..m]);
                }
                for (i, &idx) in self.order.iter().enumerate() {
                    line[idx] = at_zero + conv[i];
                }
            } else {
                product(input, &self.table, conv, work, self.cut);
                for (i, &idx) in self.order.iter().enumerate() {
                    line[idx] = at_zero + conv[i] + conv[i + m];
                }
            }
        }
        line[0] = first;
    }
}

pub struct Hybrid<F> {
    outer: AdditiveNtt<F>,
    inner: AdditiveNtt<F>,
    offsets: Vec<F>,
    axes: Vec<Axis<F>>,
    scatter: Vec<usize>,
    gather: Vec<usize>,
    work: Vec<F>,
    scratch: Vec<F>,
}

fn powers<F: Field>(x: F, n: usize) -> Vec<F> {
    let mut list = Vec::with_capacity(n);
    let mut y = F::ONE;
    for _ in 0..n {
        list.push(y);
        y *= x;
    }
    list
}

impl<F: BinaryField> Hybrid<F> {
    /// Split a Cantor chain into an additive quotient and multiplicative subfield slices.
    ///
    /// The word projection must distinguish all points of the small subfield.
    pub fn new(
        basis: &[F],
        shift: F,
        d: usize,
        method: Method,
        cut: usize,
        word: impl Fn(F) -> u128,
    ) -> Self {
        assert!(matches!(d, 2 | 4 | 8 | 16) && d <= basis.len() && cut > 0);
        assert_eq!(basis[0], F::ONE);
        assert!(
            basis
                .windows(2)
                .all(|pair| pair[0] == pair[1].square() + pair[1]),
            "expected a Cantor chain"
        );
        let n = (1 << d) - 1;
        let factors: Vec<usize> = [3, 5, 17, 257]
            .into_iter()
            .take(d.ilog2() as usize)
            .collect();
        assert_eq!(n, factors.iter().product::<usize>());
        let outer_shift = (0..d).fold(shift, |x, _| x.square() + x);
        let outer = AdditiveNtt::new(&basis[..basis.len() - d], outer_shift).unwrap();
        let inner = AdditiveNtt::new(&basis[..d], F::ZERO).unwrap();
        let offsets = AdditiveNtt::new(&basis[d..], shift).unwrap();
        let offsets = (0..offsets.size())
            .map(|i| offsets.point(i).unwrap())
            .collect();
        let generator = (1..=n)
            .map(|k| inner.point(k).unwrap())
            .find(|x| factors.iter().all(|p| x.pow((n / p) as u128) != F::ONE))
            .unwrap();
        assert_eq!(generator.pow(n as u128), F::ONE);
        let table = powers(generator, n);
        let mut point_index = (1..=n)
            .map(|i| (word(inner.point(i).unwrap()), i))
            .collect::<Vec<_>>();
        point_index.sort_unstable();
        assert!(point_index.windows(2).all(|w| w[0].0 != w[1].0));
        let axes = factors
            .iter()
            .map(|&p| Axis::new(p, table[n / p], method, cut))
            .collect();
        let mut scatter = vec![0; n];
        let mut gather = vec![0; n];
        // Coefficient k goes to the mixed-radix position with digits k mod p.
        // Output digits j_p label the point g^(sum j_p*(n/p)).
        for (i, dst) in scatter.iter_mut().enumerate() {
            let (mut stride, mut flat, mut exponent) = (1, 0, 0);
            for &p in &factors {
                flat += (i % p) * stride;
                exponent += ((i / stride) % p) * (n / p);
                stride *= p;
            }
            gather[flat] = i;
            *dst = point_index[point_index
                .binary_search_by_key(&word(table[exponent % n]), |r| r.0)
                .unwrap()]
            .1;
        }
        let max_p = *factors.last().unwrap();
        let scratch = vec![F::ZERO; 8 * max_p];
        Self {
            outer,
            inner,
            offsets,
            axes,
            gather,
            scatter,
            work: vec![F::ZERO; n],
            scratch,
        }
    }

    /// Payload of the non-NTT plan vectors plus reused work and scratch, in bytes.
    pub fn bytes(&self) -> usize {
        let fields = self.offsets.len()
            + self.work.len()
            + self.scratch.len()
            + self.axes.iter().map(|a| a.table.len()).sum::<usize>();
        let indices = self.gather.len()
            + self.scatter.len()
            + self.axes.iter().map(|a| a.order.len()).sum::<usize>();
        fields * size_of::<F>() + indices * size_of::<usize>()
    }

    fn inner_dft(&mut self, data: &mut [F], inverse: bool) {
        let n = self.work.len();
        let a = data[0];
        if inverse {
            for (dst, &i) in self.work.iter_mut().zip(&self.scatter) {
                *dst = data[i];
            }
        } else {
            data[0] += data[n];
            for (dst, &i) in self.work.iter_mut().zip(&self.gather) {
                *dst = data[i];
            }
        }
        let mut stride = 1;
        for axis in &self.axes {
            let (line, scratch) = self.scratch.split_at_mut(axis.p);
            for block in self.work.chunks_exact_mut(stride * axis.p) {
                for j in 0..stride {
                    for (dst, &v) in line.iter_mut().zip(block[j..].iter().step_by(stride)) {
                        *dst = v;
                    }
                    axis.run(line, scratch);
                    for (dst, &v) in block[j..].iter_mut().step_by(stride).zip(line.iter()) {
                        *dst = v;
                    }
                }
            }
            stride *= axis.p;
        }
        data[0] = a;
        if inverse {
            // DFT squared is exponent negation times n. Every axis has odd
            // length, so n is one in F. Undo folding with the isolated value.
            data[n] = self.work[0] + a;
            for (&k, &v) in self.gather[1..].iter().zip(&self.work[1..]) {
                data[n - k] = v;
            }
        } else {
            for (&idx, &v) in self.scatter.iter().zip(&self.work) {
                data[idx] = v;
            }
        }
    }

    /// Evaluate or interpolate full-field words on the original affine domain.
    pub fn run(&mut self, data: &mut [F], inverse: bool) {
        let size = self.inner.size();
        if !inverse {
            self.outer.forward_batch(data, size).unwrap();
        }
        for (index, block) in data.chunks_exact_mut(size).enumerate() {
            if inverse {
                self.inner_dft(block, true);
                self.inner.monomial_to_novel(block).unwrap();
            }
            // Translation acts by a shear on each bit, since w_i is additive.
            let mut t = self.offsets[index];
            for i in 0..self.inner.basis().len() {
                if t.is_zero() {
                    break;
                }
                let h = 1 << i;
                for pair in block.chunks_exact_mut(h * 2) {
                    let (lo, hi) = pair.split_at_mut(h);
                    for (x, y) in lo.iter_mut().zip(hi.iter()) {
                        *x += y.mul_by_constant(t);
                    }
                }
                t = t.square() + t;
            }
            if !inverse {
                self.inner.novel_to_monomial(block).unwrap();
                self.inner_dft(block, false);
            }
        }
        if inverse {
            self.outer.inverse_batch(data, size).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyet_field::Binary64;

    #[test]
    fn circular_karatsuba_preserves_wraparound() {
        for k in 0..=8 {
            let m = 1 << k;
            let x = (0..m)
                .map(|i| Binary64::from_bits((i as u64).wrapping_mul(0x712c3c92ef59aaa1)).unwrap())
                .collect::<Vec<_>>();
            let mut expected = vec![Binary64::ZERO; m];
            for i in 0..m {
                for j in 0..m {
                    expected[(i + j) % m] += x[i] * x[j].square();
                }
            }
            let y = x.iter().map(|v| v.square()).collect::<Vec<_>>();
            for cut in [1, 2, 4, 8, 16] {
                let mut actual = vec![Binary64::ZERO; m];
                cyclic(&x, &y, &mut actual, &mut vec![Binary64::ZERO; 4 * m], cut);
                assert_eq!(actual, expected);
                let mut a = x.clone();
                let mut b = y.clone();
                translate_one(&mut a);
                translate_one(&mut b);
                truncated(&a, &b, &mut actual, &mut vec![Binary64::ZERO; 4 * m], cut);
                translate_one(&mut actual);
                assert_eq!(actual, expected);
            }
        }
    }
}
