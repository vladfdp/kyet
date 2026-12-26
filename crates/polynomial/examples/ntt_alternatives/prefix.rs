//! Truncated evaluation with or without a preserved coefficient suffix.
//!
//! The one path that intersects the truncation boundary is handled here.
//! Every complete left subtree is an ordinary reusable kyet transform.

use kyet_field::BinaryField;
use kyet_polynomial::AdditiveNtt;

/// Boundary path for one prefix length and one ordered affine domain.
pub(super) struct Prefix<F> {
    tree: Vec<Node<F>>,
    n: usize,
    count: usize,
}

enum Node<F> {
    Complete(AdditiveNtt<F>),
    Left { half: usize, t: F },
    Both { left: AdditiveNtt<F>, t: F },
}

#[inline]
fn xor<F: BinaryField>(a: &mut [F], b: &[F]) {
    debug_assert_eq!(a.len(), b.len());
    for (x, &y) in a.iter_mut().zip(b) {
        *x += y;
    }
}

#[inline]
fn update<F: BinaryField>(a: &mut [F], b: &[F], t: F) {
    debug_assert_eq!(a.len(), b.len());
    if t.is_zero() {
        return;
    }
    if t.is_one() {
        xor(a, b);
        return;
    }
    if F::HAS_SPECIALIZED_MUL_PAIR {
        let (p, r) = a.as_chunks_mut::<2>();
        let (q, s) = b.as_chunks::<2>();
        for (x, &y) in p.iter_mut().zip(q) {
            let [u, v] = F::mul_pair(y, t);
            x[0] += u;
            x[1] += v;
        }
        if !r.is_empty() {
            r[0] += s[0].mul_by_constant(t);
        }
    } else {
        for (x, &y) in a.iter_mut().zip(b) {
            *x += y.mul_by_constant(t);
        }
    }
}

// Compute w_i(x) by reducing x and the directions modulo each lower span.
fn at<F: BinaryField>(basis: &[F], mut x: F) -> F {
    let mut image = basis.to_vec();
    for i in 0..image.len() - 1 {
        let d = image[i];
        for u in &mut image[i + 1..] {
            *u *= *u + d;
        }
        x *= x + d;
    }
    x / *image.last().unwrap()
}

impl<F: BinaryField> Prefix<F> {
    /// Prepares the subplans for the first count points of a nonempty domain.
    ///
    /// The prefix length must be between one and the full domain size.
    pub(super) fn new(domain: &AdditiveNtt<F>, count: usize) -> Self {
        let n = domain.size();
        assert!((1..=n).contains(&count));
        let mut tree = Vec::new();
        let mut basis = domain.basis();
        let mut shift = domain.shift();
        let mut k = count;
        while k != 1 << basis.len() {
            let half = 1 << (basis.len() - 1);
            let t = at(basis, shift);
            let (&b, lo) = basis.split_last().unwrap();
            basis = lo;
            if k <= half {
                tree.push(Node::Left { half, t });
            } else {
                let left = AdditiveNtt::new(lo, shift).unwrap();
                tree.push(Node::Both { left, t });
                k -= half;
                shift += b;
            }
        }
        tree.push(Node::Complete(AdditiveNtt::new(basis, shift).unwrap()));
        Self { tree, n, count }
    }

    /// Converts the first count coefficients into evaluations or back.
    ///
    /// Pass count elements to assume zero trailing coefficients, or n to
    /// retain a supplied coefficient suffix. Both forms use no heap scratch.
    pub(super) fn apply<const INV: bool>(&self, values: &mut [F]) {
        assert!(values.len() == self.n || values.len() == self.count);
        let (x, tail) = values.split_at_mut(self.count);
        Self::convert::<INV>(&self.tree, x, tail)
    }

    // Only the active prefix is replaced. Tail is either the complete
    // coefficient suffix or empty for a virtual all-zero suffix.
    fn convert<const INV: bool>(nodes: &[Node<F>], x: &mut [F], tail: &mut [F]) {
        let (step, rest) = nodes.split_first().unwrap();
        match step {
            Node::Complete(full) => {
                if INV {
                    full.inverse(x)
                } else {
                    full.forward(x)
                }
                .unwrap();
            }
            Node::Left { half, t } => {
                if tail.is_empty() {
                    return Self::convert::<INV>(rest, x, tail);
                }
                let (low, high) = tail.split_at_mut(*half - x.len());
                let (b0, b1) = high.split_at(x.len());
                if !INV {
                    update(x, b0, *t);
                }
                // The next node needs the actual suffix of L = A + tB.
                // Recreate and then undo just this suffix in the caller's space.
                update(low, b1, *t);
                Self::convert::<INV>(rest, x, low);
                update(low, b1, *t);
                if INV {
                    update(x, b0, *t);
                }
            }
            Node::Both { left, t } => {
                let (a, b) = x.split_at_mut(left.size());
                if INV {
                    left.inverse(a).unwrap();
                }
                let (a0, a1) = a.split_at_mut(b.len());
                if !INV {
                    update(a0, b, *t);
                    if !tail.is_empty() {
                        update(a1, tail, *t);
                    }
                    xor(b, a0);
                }
                // R = L + B. With no supplied tail, L's own suffix already
                // holds the needed R suffix. The recursive call preserves it.
                if tail.is_empty() {
                    Self::convert::<INV>(rest, b, a1);
                } else {
                    xor(tail, a1);
                    Self::convert::<INV>(rest, b, tail);
                    xor(tail, a1);
                }
                if INV {
                    xor(b, a0);
                    update(a0, b, *t);
                    if !tail.is_empty() {
                        update(a1, tail, *t);
                    }
                } else {
                    left.forward(a).unwrap();
                }
            }
        }
    }

    /// Evaluates a dense n-element input at the requested prefix only.
    ///
    /// The remaining entries become unspecified scratch. No heap allocation.
    pub(super) fn discard_suffix(&self, mut values: &mut [F]) {
        assert_eq!(values.len(), self.n);
        for node in &self.tree {
            match node {
                Node::Complete(full) => {
                    full.forward(values).unwrap();
                    return;
                }
                Node::Left { half, t } => {
                    let (a, b) = values.split_at_mut(*half);
                    update(a, b, *t);
                    values = a;
                }
                Node::Both { left, t } => {
                    let (a, b) = values.split_at_mut(left.size());
                    update(a, b, *t);
                    xor(b, a);
                    left.forward(a).unwrap();
                    values = b;
                }
            }
        }
        unreachable!()
    }
}

/// Contracts fixed coordinates in a single pass over the coefficient rows.
///
/// For the first k points every w_i above bit ceil(log2 k)-1 is fixed.
/// A product of those fixed scalars is therefore shared by a full row.
pub(super) struct Contract<F> {
    prefix: Prefix<F>,
    weights: Vec<F>,
    n: usize,
}

impl<F: BinaryField> Contract<F> {
    /// Precomputes n / next_power_of_two(count) fixed coordinate products.
    pub(super) fn new(domain: &AdditiveNtt<F>, count: usize) -> Self {
        assert!((1..=domain.size()).contains(&count));
        let m = count.next_power_of_two().ilog2() as usize;
        let basis = domain.basis();
        let mut weights = vec![F::ONE];
        for i in m..basis.len() {
            let t = at(&basis[..=i], domain.shift());
            for j in 0..weights.len() {
                weights.push(weights[j] * t);
            }
        }
        let low = AdditiveNtt::new(&basis[..m], domain.shift()).unwrap();
        Self {
            prefix: Prefix::new(&low, count),
            weights,
            n: domain.size(),
        }
    }

    fn fold(&self, first: &mut [F], remaining: &[F], start: usize) {
        let w = first.len();
        if start == w {
            return;
        }
        for (&scalar, row) in self.weights[1..].iter().zip(remaining.chunks_exact(w)) {
            update(&mut first[start..], &row[start..], scalar);
        }
    }

    /// Evaluates only the prefix. All remaining entries are disposable.
    pub(super) fn discard_suffix(&self, values: &mut [F]) {
        assert_eq!(values.len(), self.n);
        let (first, rows) = values.split_at_mut(self.prefix.n);
        self.fold(first, rows, 0);
        self.prefix.discard_suffix(first);
    }

    /// Evaluates or recovers the prefix and exactly preserves the supplied suffix.
    pub(super) fn apply<const INV: bool>(&self, values: &mut [F]) {
        assert_eq!(values.len(), self.n);
        let (first, rows) = values.split_at_mut(self.prefix.n);
        self.fold(first, rows, if INV { self.prefix.count } else { 0 });
        self.prefix.apply::<INV>(first);
        self.fold(first, rows, if INV { 0 } else { self.prefix.count });
    }
}
