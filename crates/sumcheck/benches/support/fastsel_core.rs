//! Experimental delayed parity kernels for the dense selector benchmark.
//! Shared by the benchmark and its differential tests. No library entry point.

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly, UnivariatePoly};
use kyet_sumcheck::{Circuit, Direct, PackedBits, Prover, RoundPolynomial, Table};

// One product per internal node. In characteristic two the left and
// right child weights sum to their parent.
fn weights(point: &[Q]) -> Vec<Q> {
    let mut weights = Vec::with_capacity(1 << point.len());
    weights.push(Q::ONE);
    for &r in point {
        for i in 0..weights.len() {
            let right = weights[i] * r;
            weights[i] += right;
            weights.push(right);
        }
    }
    weights
}

// Mask m denotes the low-coordinate Boolean table with set bits in m.
fn subset(point: &[Q]) -> Vec<Q> {
    let weights = weights(point);
    let mut values = vec![Q::ZERO; 1 << weights.len()];
    for m in 1..values.len() {
        values[m] = values[m & (m - 1)] + weights[m.trailing_zeros() as usize];
    }
    values
}

// One endpoint uses 2, 4 or 8 consecutive Boolean vertices. Its slope
// has mask even XOR odd because evaluation is linear over F2.
fn bucket_message<const SLOTS: usize>(
    bytes: &[u8],
    point: &[Q],
    b: &Mle<Q>,
    q: &Mle<Q>,
    sum: Q,
) -> RoundPolynomial<Q> {
    let width = SLOTS.ilog2() as usize;
    let mask = |i: usize| {
        let start = i * width;
        usize::from(bytes[start / 8] >> (start % 8)) & (SLOTS - 1)
    };
    let mut buckets = [[Q::ZERO; 3]; SLOTS];
    let left = b.evaluations().as_chunks::<2>().0;
    let right = q.evaluations().as_chunks::<2>().0;
    for (i, (&[a, b], &[x, y])) in left.iter().zip(right).enumerate() {
        let even = mask(2 * i);
        let delta = even ^ mask(2 * i + 1);
        let p0 = a * x;
        let p2 = (a + b) * (x + y);
        let p1 = p0 + p2 + b * y;
        buckets[even][0] += p0;
        buckets[even][1] += p2;
        buckets[delta][1] += p1;
        buckets[delta][2] += p2;
    }
    let [mut c0, mut c2, mut c3] = [Q::ZERO; 3];
    for (w, &[a, b, c]) in subset(point).into_iter().zip(&buckets).skip(1) {
        c0 += w * a;
        c2 += w * b;
        c3 += w * c;
    }
    RoundPolynomial::from_coefficients(vec![c0, sum + c2 + c3, c2, c3])
}

// After three challenges, each byte gives one scalar. A fourth challenge
// combines two bytes using two 256-entry tables instead of 65,536 entries.
fn parity_after(bytes: &[u8], point: &[Q]) -> Mle<Q> {
    let mut low = subset(&point[..3]);
    let values = if point.len() == 3 {
        bytes.iter().map(|&m| low[usize::from(m)]).collect()
    } else {
        let high: Vec<_> = low
            .iter_mut()
            .map(|w| {
                let t = *w * point[3];
                *w += t;
                t
            })
            .collect();
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[a, b]| low[usize::from(a)] + high[usize::from(b)])
            .collect()
    };
    Mle::from_evaluations(values).unwrap()
}

/// Compute the prepared first message, bucket rounds 2 through STOP,
/// and use typed extension slices for every remaining round. Each reply
/// must accept the polynomial before returning the next challenge.
pub(super) fn masked<const STOP: usize>(
    parity: &Mle<F2>,
    b: &Mle<B>,
    q: &Mle<Q>,
    expected: Q,
    mut reply: impl FnMut(RoundPolynomial<Q>) -> Q,
) -> Vec<Q> {
    let n = parity.num_vars();
    assert!(matches!(STOP, 3 | 4) && n >= STOP);
    let c = Circuit::from_products(3, &[(Q::ONE, &[0, 1, 2])]).unwrap();
    let t = [Table::Bit(parity), Table::Base(b), Table::Extension(q)];
    let (sum, mut first) = Prover::prepare_direct(&c, n, &t, Direct::Simd).unwrap();
    assert_eq!(sum, expected);
    let mut point = [Q::ZERO; STOP];
    let g = first.round_polynomial().unwrap();
    let r = reply(g.clone());
    point[0] = r;
    let mut claim = g.evaluate(r);
    drop(first);
    // Fold only the two non-Boolean columns until the mask handoff.
    let mut b = b.fold_ext(r).unwrap();
    let mut q = q.fold(r).unwrap();
    let packed = PackedBits::pack(parity);
    for i in 1..STOP {
        let s = packed.bytes();
        let g = match i {
            1 => bucket_message::<4>(s, &point[..i], &b, &q, claim),
            2 => bucket_message::<16>(s, &point[..i], &b, &q, claim),
            3 => bucket_message::<256>(s, &point[..i], &b, &q, claim),
            _ => unreachable!(),
        };
        let r = reply(g.clone());
        point[i] = r;
        claim = g.evaluate(r);
        b.fold_in_place(r).unwrap();
        q.fold_in_place(r).unwrap();
    }
    let selector = parity_after(packed.bytes(), &point);
    drop(packed);
    let tail = [&selector, &b, &q].map(Table::Extension);
    let mut prover = Prover::direct(&c, n - STOP, &tail, Some(claim), Direct::Simd).unwrap();
    for _ in STOP..n {
        let r = reply(prover.round_polynomial().unwrap());
        prover.bind(r).unwrap();
    }
    prover.finish().unwrap()
}
