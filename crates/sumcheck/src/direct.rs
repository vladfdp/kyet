//! Slice kernels for designated, unscaled products of two or three inputs.

use alloc::vec;
use kyet_field::{
    Binary64 as B, Binary64ProductSum as Sum, BinaryField, ExtensionField, F2, Field,
    Quadratic128 as Q,
};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;

use crate::{Circuit, RoundPolynomial, Table, kernels};

/// Arithmetic used for direct product rounds.
///
/// These kernels recognize an unscaled product of two or three input
/// gates, including repeated factors and either cubic association. Other
/// graphs and unsupported field combinations use the general fallback.
/// All three modes sum adjacent endpoint columns before squaring when a
/// quadratic uses the same input ID twice.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direct {
    /// Accumulate scalar field products using native typed slices.
    Scalar,
    /// Reduce the outer sums of carryless products once per coefficient
    /// within each scan range. Parallel scans add the reduced partial sums.
    Deferred,
    /// Pair two suffixes per iteration with deferred reduction. Uses
    /// PMULL and PMULL2 on supported Apple targets and portable operations
    /// elsewhere. A single remaining suffix takes the deferred scalar path.
    Simd,
}

pub(crate) struct Scan {
    pub(crate) method: Direct,
    #[cfg(feature = "parallel")]
    pub(crate) workers: usize,
}

pub(crate) fn message(
    circuit: &Circuit<Q>,
    tables: &[Table<'_>],
    sum: Option<Q>,
    mode: Scan,
) -> Option<RoundPolynomial<Q>> {
    dispatch(circuit, |i| tables[i], sum, mode)
}

pub(crate) fn uniform(
    circuit: &Circuit<Q>,
    tables: &[Mle<Q>],
    sum: Option<Q>,
    mode: Scan,
) -> Option<RoundPolynomial<Q>> {
    dispatch(circuit, |i| Table::Extension(&tables[i]), sum, mode)
}

// Commutativity lets the narrowest two operands form the inner quadratic.
fn dispatch<'a>(
    circuit: &Circuit<Q>,
    table: impl Fn(usize) -> Table<'a>,
    sum: Option<Q>,
    mode: Scan,
) -> Option<RoundPolynomial<Q>> {
    use Table::*;
    let rank = |x: &Table<'_>| match x {
        Bit(_) => 0,
        Base(_) => 1,
        Extension(_) => 2,
    };
    let select = |x: F2, y: B| if bool::from(x) { y } else { B::ZERO };
    if let Some(ids) = kernels::product(circuit, circuit.output()) {
        if ids[0] == ids[1] {
            let (constant, leading) = square_values(table(ids[0]), &mode);
            return Some(RoundPolynomial::from_coefficients(vec![
                constant,
                Q::ZERO,
                leading,
            ]));
        }
        let mut columns = ids.map(table);
        columns.sort_unstable_by_key(rank);
        return Some(match columns {
            [Base(a), Base(b)] => run::<B, B, B, B, Sum>(None, a, b, sum, mode, |x, y| x * y),
            [Base(a), Extension(b)] => {
                run::<B, B, Q, Q, [Sum; 2]>(None, a, b, sum, mode, |x, y| x * y)
            }
            [Extension(a), Extension(b)] => {
                run::<Q, Q, Q, Q, [Sum; 3]>(None, a, b, sum, mode, |x, y| x * y)
            }
            _ => return None,
        });
    }
    let mut columns = kernels::triple(circuit)?.map(table);
    columns.sort_unstable_by_key(rank);
    Some(match columns {
        [Base(x), Base(a), Base(b)] => {
            run::<B, B, B, B, Sum>(Some(x), a, b, sum, mode, |x, y| x * y)
        }
        [Extension(x), Extension(a), Extension(b)] => {
            run::<Q, Q, Q, Q, [Sum; 3]>(Some(x), a, b, sum, mode, |x, y| x * y)
        }
        [Bit(x), Base(a), Extension(b)] => {
            run::<F2, B, Q, Q, [Sum; 2]>(Some(x), a, b, sum, mode, select)
        }
        [Bit(x), Base(a), Base(b)] => run::<F2, B, B, B, Sum>(Some(x), a, b, sum, mode, select),
        [Base(x), Base(a), Extension(b)] => {
            run::<B, B, Q, Q, [Sum; 2]>(Some(x), a, b, sum, mode, |x, y| x * y)
        }
        [Base(x), Extension(a), Extension(b)] => {
            run::<B, Q, Q, Q, [Sum; 3]>(Some(x), a, b, sum, mode, |x, y| y.mul_base(x))
        }
        [Bit(x), Extension(a), Extension(b)] => {
            run::<F2, Q, Q, Q, [Sum; 3]>(Some(x), a, b, sum, mode, |x, y| {
                if bool::from(x) { y } else { Q::ZERO }
            })
        }
        _ => return None,
    })
}

fn square_values(table: Table<'_>, _mode: &Scan) -> (Q, Q) {
    #[cfg(feature = "parallel")]
    let workers = _mode.workers;
    #[cfg(not(feature = "parallel"))]
    let workers = 1;

    match table {
        Table::Bit(a) => {
            let (lo, hi) = square(a, workers);
            let embed = |b: F2| if bool::from(b) { Q::ONE } else { Q::ZERO };
            (embed(lo), embed(hi))
        }
        Table::Base(a) => {
            let (lo, hi) = square(a, workers);
            (Q::embed(lo), Q::embed(hi))
        }
        Table::Extension(a) => square(a, workers),
    }
}

/// Returns the constant and quadratic terms of the sum of squared lines.
/// For even and odd sums E and O, additivity of Frobenius gives
/// E² + (E + O)² T². The linear coefficient always vanishes.
pub(crate) fn square<F: BinaryField + Send + Sync>(table: &Mle<F>, workers: usize) -> (F, F) {
    let (pairs, rest) = table.evaluations().as_chunks::<2>();
    debug_assert!(rest.is_empty() && (1..=pairs.len()).contains(&workers));
    let partial = |r: core::ops::Range<usize>| {
        pairs[r]
            .iter()
            .fold((F::ZERO, F::ZERO), |(even, odd), &[a, b]| {
                (even + a, odd + b)
            })
    };
    #[cfg(feature = "parallel")]
    let (even, odd) = if workers > 1 {
        crate::prover::reduce_blocks(workers, pairs.len(), partial, |sum, part| {
            sum.0 += part.0;
            sum.1 += part.1;
        })
    } else {
        partial(0..pairs.len())
    };
    #[cfg(not(feature = "parallel"))]
    let (even, odd) = partial(0..pairs.len());
    (even.square(), (even + odd).square())
}

#[inline]
fn run<X: Field + Sync, L: Field + Sync, R: Field + Sync, S: Dot<L, R>, D: Dot<L, R>>(
    x: Option<&Mle<X>>,
    a: &Mle<L>,
    b: &Mle<R>,
    sum: Option<Q>,
    mode: Scan,
    mul: impl Fn(X, L) -> L + Sync,
) -> RoundPolynomial<Q> {
    match mode.method {
        Direct::Scalar => scan::<1, X, L, R, S>(x, a, b, sum, mode, mul),
        Direct::Simd if a.evaluations().len() >= 4 => {
            scan::<2, X, L, R, D>(x, a, b, sum, mode, mul)
        }
        _ => scan::<1, X, L, R, D>(x, a, b, sum, mode, mul),
    }
}

// A validated column has a power-of-two length. Each block contains W
// complete adjacent pairs, with W = 2 only for lengths of at least four.
#[inline]
fn blocks<const W: usize, F: Field>(table: &Mle<F>) -> &[[[F; 2]; W]] {
    let (pairs, rest) = table.evaluations().as_chunks::<2>();
    debug_assert!(rest.is_empty());
    let (blocks, rest) = pairs.as_chunks::<W>();
    debug_assert!(rest.is_empty());
    blocks
}

/// Accumulate endpoints, leading coefficient and (for cubics) the quadratic term.
fn scan<const W: usize, X: Field + Sync, L: Field + Sync, R: Field + Sync, D: Dot<L, R>>(
    x: Option<&Mle<X>>,
    a: &Mle<L>,
    b: &Mle<R>,
    sum: Option<Q>,
    _mode: Scan,
    mul: impl Fn(X, L) -> L + Sync,
) -> RoundPolynomial<Q> {
    let x = x.map(blocks::<W, X>);
    let a = blocks::<W, L>(a);
    let b = blocks::<W, R>(b);
    let need_one = sum.is_none();
    let partial = |range: core::ops::Range<usize>| {
        let x = x.map(|t| &t[range.clone()]);
        let a = &a[range.clone()];
        let b = &b[range];
        let mut zero = D::EMPTY;
        let mut one = D::EMPTY;
        let mut middle = D::EMPTY;
        let mut leading = D::EMPTY;

        for (i, (&a, &b)) in a.iter().zip(b).enumerate() {
            let lo = b.map(|[v, _]| v);
            let slope = b.map(|[v, w]| v + w);
            let mut p0 = a.map(|[v, _]| v);
            let mut p_at_one = a.map(|[_, w]| w);
            let mut top = a.map(|[v, w]| v + w);
            if let Some(x) = x {
                // Recover the inner linear coefficient locally. Only the
                // aggregate root can use the verifier's running sum.
                let mut p1 = [L::ZERO; W];
                for j in 0..W {
                    let [v, w] = x[i][j];
                    p0[j] = mul(v, p0[j]);
                    p_at_one[j] = mul(w, p_at_one[j]);
                    top[j] = mul(v + w, top[j]);
                    p1[j] = p_at_one[j] + p0[j] + top[j];
                }
                middle.add(top, lo);
                middle.add(p1, slope);
            }
            zero.add(p0, lo);
            leading.add(top, slope);
            if need_one {
                one.add(p_at_one, b.map(|[_, w]| w));
            }
        }

        [
            zero.finish(),
            if need_one { one.finish() } else { Q::ZERO },
            if x.is_some() {
                middle.finish()
            } else {
                Q::ZERO
            },
            leading.finish(),
        ]
    };
    #[cfg(feature = "parallel")]
    let totals = if _mode.workers > 1 {
        crate::prover::reduce_blocks(_mode.workers, a.len(), partial, |sum, part| {
            for (dst, x) in sum.iter_mut().zip(part) {
                *dst += x;
            }
        })
    } else {
        partial(0..a.len())
    };
    #[cfg(not(feature = "parallel"))]
    let totals = partial(0..a.len());
    // Reconstruct against the global claim once, after all ranges merge.
    let [c0, one, c2, top] = totals;
    let s = sum.unwrap_or(c0 + one);
    let coefficients = if x.is_some() {
        vec![c0, s + c2 + top, c2, top]
    } else {
        vec![c0, s + top, top]
    };
    RoundPolynomial::from_coefficients(coefficients)
}

// Each output coefficient is a sum of products in its root operand fields.
pub(crate) trait Dot<L, R> {
    const EMPTY: Self;
    fn add<const W: usize>(&mut self, a: [L; W], b: [R; W]);
    fn finish(self) -> Q;
}

impl Dot<B, B> for B {
    const EMPTY: Self = B::ZERO;

    #[inline]
    fn add<const W: usize>(&mut self, a: [B; W], b: [B; W]) {
        for i in 0..W {
            *self += a[i] * b[i];
        }
    }

    fn finish(self) -> Q {
        Q::embed(self)
    }
}

impl Dot<B, Q> for Q {
    const EMPTY: Self = Q::ZERO;

    #[inline]
    fn add<const W: usize>(&mut self, a: [B; W], b: [Q; W]) {
        for i in 0..W {
            *self += b[i].mul_base(a[i]);
        }
    }

    fn finish(self) -> Q {
        self
    }
}

impl Dot<Q, Q> for Q {
    const EMPTY: Self = Q::ZERO;

    #[inline]
    fn add<const W: usize>(&mut self, a: [Q; W], b: [Q; W]) {
        for i in 0..W {
            *self += a[i] * b[i];
        }
    }

    fn finish(self) -> Q {
        self
    }
}

impl Dot<B, B> for Sum {
    const EMPTY: Self = Sum::ZERO;

    #[inline]
    fn add<const W: usize>(&mut self, a: [B; W], b: [B; W]) {
        if W == 2 {
            self.add_pair([a[0], a[1]], [b[0], b[1]]);
        } else {
            debug_assert_eq!(W, 1);
            self.add_product(a[0], b[0]);
        }
    }

    fn finish(self) -> Q {
        Q::embed(self.finish())
    }
}

impl Dot<B, Q> for [Sum; 2] {
    const EMPTY: Self = [Sum::ZERO; 2];

    #[inline]
    fn add<const W: usize>(&mut self, a: [B; W], b: [Q; W]) {
        let y = b.map(Q::into_components);
        self[0].add(a, y.map(|v| v.0));
        self[1].add(a, y.map(|v| v.1));
    }

    fn finish(self) -> Q {
        Q::new(self[0].finish(), self[1].finish())
    }
}

impl Dot<Q, Q> for [Sum; 3] {
    const EMPTY: Self = [Sum::ZERO; 3];

    #[inline]
    fn add<const W: usize>(&mut self, a: [Q; W], b: [Q; W]) {
        // Sum the three Karatsuba products separately. Multiplication by
        // the fixed generator is linear and can follow the reductions.
        let x = a.map(Q::into_components);
        let y = b.map(Q::into_components);
        self[0].add(x.map(|v| v.0), y.map(|v| v.0));
        self[1].add(x.map(|v| v.1), y.map(|v| v.1));
        self[2].add(x.map(|v| v.0 + v.1), y.map(|v| v.0 + v.1));
    }

    fn finish(self) -> Q {
        let [lo, hi, cross] = self.map(Sum::finish);
        let constant = lo + hi;
        let generator = B::from_bits(2).unwrap();
        Q::new(constant, cross + constant + hi * generator)
    }
}
