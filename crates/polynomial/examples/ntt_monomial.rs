//! Compare Cantor-domain transforms starting from *monomial* coefficients.
//!
//! The recursive schedule interleaves Taylor expansion and evaluation.
//! The sparse schedule splits by a subspace polynomial at each node.
//! Both use the same normalized twiddles and index order as the library.

#![forbid(unsafe_code)]

use kyet_field::{Binary64 as F, Field};
use kyet_polynomial::{AdditiveNtt, UnivariateCoefficientPolynomial, UnivariatePoly};
use std::{hint::black_box, time::Instant};

fn add(dst: &mut [F], src: &[F]) {
    debug_assert_eq!(dst.len(), src.len());
    for (a, &b) in dst.iter_mut().zip(src) {
        *a += b;
    }
}

// Split by X^h + X^gap. With gap <= h/2, only the upper end of
// the quotient contributes to its lower end, once.
fn binomial<const INV: bool>(data: &mut [F], h: usize, gap: usize) {
    for chunk in data.chunks_exact_mut(h * 2) {
        let (lo, hi) = chunk.split_at_mut(h);
        let (bottom, top) = hi.split_at_mut(h - gap);
        if !INV {
            add(&mut bottom[..gap], top);
        }
        add(&mut lo[gap..], bottom);
        if INV {
            add(&mut bottom[..gap], top);
        }
    }
}

struct Plan {
    // All candidates reuse the full table. Report its cost separately.
    rows: Vec<Vec<F>>,
}

impl Plan {
    fn new(m: usize, mut shift: F) -> Self {
        let mut rows = Vec::with_capacity(m);
        for i in 0..m {
            let mut row = vec![shift; 1 << (m - i - 1)];
            for j in 1..row.len() {
                let b = j.trailing_zeros() as usize;
                row[j] = row[j & (j - 1)] + F::CANTOR_BASIS[b + 1];
            }
            rows.push(row);
            shift = shift.square() + shift;
        }
        Self { rows }
    }

    fn butterfly<const INV: bool>(&self, data: &mut [F], start: usize, bit: usize) {
        let h = 1 << bit;
        let row = &self.rows[bit][start >> (bit + 1)..];
        for (chunk, &t) in data.chunks_exact_mut(2 * h).zip(row) {
            let (lo, hi) = chunk.split_at_mut(h);
            for (a, b) in lo.iter_mut().zip(hi) {
                if INV {
                    *b += *a;
                }
                *a += *b * t;
                if !INV {
                    *b += *a;
                }
            }
        }
    }

    /// Converts the low dimensions per tile, reusing the production arithmetic order.
    fn local<const INV: bool>(&self, data: &mut [F], start: usize, base: usize, m: usize) {
        if m == 0 {
            return;
        }
        let levels = if m == 1 {
            0
        } else {
            (m - 1).ilog2() as usize + 1
        };
        if INV {
            for i in base..base + m {
                self.butterfly::<true>(data, start, i);
            }
        }
        for level in 0..levels {
            let k = 1 << if INV { level } else { levels - 1 - level };
            for step in 0..m {
                let i = if INV { step } else { m - 1 - step };
                if i & k != 0 {
                    binomial::<INV>(data, 1 << (base + i), 1 << (base + i - k));
                }
            }
        }
        if !INV {
            for i in (base..base + m).rev() {
                self.butterfly::<false>(data, start, i);
            }
        }
    }

    /// Converts and evaluates the high columns before expanding the low rows.
    fn dyadic<const INV: bool>(
        &self,
        data: &mut [F],
        start: usize,
        base: usize,
        m: usize,
        cut: usize,
    ) {
        if m <= cut {
            self.local::<INV>(data, start, base, m);
            return;
        }
        let k = 1usize << (m - 1).ilog2();
        let stride = 1 << (base + k);
        if !INV {
            for j in (0..m - k).rev() {
                binomial::<false>(data, stride << j, 1 << (base + j));
            }
            self.dyadic::<false>(data, start, base + k, m - k, cut);
        }
        for (i, row) in data.chunks_exact_mut(stride).enumerate() {
            self.dyadic::<INV>(row, start + i * stride, base, k, cut);
        }
        if INV {
            self.dyadic::<true>(data, start, base + k, m - k, cut);
            for j in 0..m - k {
                binomial::<true>(data, stride << j, 1 << (base + j));
            }
        }
    }

    /// Cantor's one-layer split. Submasks of i give the nonzero binomial
    /// coefficients in (Frobenius + identity)^i over GF(2).
    fn sparse<const INV: bool>(&self, data: &mut [F]) {
        let m = self.rows.len();
        for step in 0..m {
            let i = if INV { step } else { m - 1 - step };
            let h = 1 << i;
            if INV {
                self.butterfly::<true>(data, 0, i);
            }
            for node in data.chunks_exact_mut(h * 2) {
                let (lo, hi) = node.split_at_mut(h);
                let adjust = |hi: &mut [F]| {
                    let mut j = i;
                    let (bottom, top) = hi.split_at_mut(h / 2);
                    while j != 0 {
                        j = (j - 1) & i;
                        let e = 1 << j;
                        add(&mut bottom[..e], &top[h / 2 - e..]);
                    }
                };
                if !INV {
                    adjust(hi);
                }
                let mut j = i;
                while j != 0 {
                    j = (j - 1) & i;
                    let e = 1 << j;
                    add(&mut lo[e..], &hi[..h - e]);
                }
                if INV {
                    adjust(hi);
                }
            }
            if !INV {
                self.butterfly::<false>(data, 0, i);
            }
        }
    }
}

fn seed(m: usize) -> Vec<F> {
    let mut x = 0x9e3779b97f4a7c15u64;
    (0..1 << m)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            F::from_bits(x).unwrap()
        })
        .collect()
}

fn run<const INV: bool>(m: usize, reverse: bool, samples: usize) {
    let shift = F::from_bits(0x7003_e32a_706e_5bc4).unwrap();
    let library = AdditiveNtt::<F>::cantor(m, shift).unwrap();
    let plan = Plan::new(m, shift);
    let input = seed(m);
    let poly = UnivariateCoefficientPolynomial::from_coefficients(input.clone());
    let evals = library.evaluate(&poly).unwrap();
    for j in [0, input.len() / 3, input.len() - 1] {
        assert_eq!(evals[j], poly.evaluate(library.point(j).unwrap()));
    }
    let (source, expected) = if INV {
        (&evals, &input)
    } else {
        (&input, &evals)
    };
    let baseline = |v: &mut [F]| {
        if INV {
            library.inverse(v).unwrap();
            library.novel_to_monomial(v).unwrap();
        } else {
            library.monomial_to_novel(v).unwrap();
            library.forward(v).unwrap();
        }
    };
    let mut cuts = [0, 1, 2, 4, 8, 16, 32];
    if reverse {
        cuts.reverse();
    }
    let mut work = source.clone();
    for cut in cuts {
        let candidate = |v: &mut [F]| {
            if cut == 0 {
                plan.sparse::<INV>(v);
            } else {
                plan.dyadic::<INV>(v, 0, 0, m, cut);
            }
        };
        work.copy_from_slice(source);
        candidate(&mut work);
        assert_eq!(&work, expected, "log_size={m} cut={cut} inverse={INV}");
        for sample in 0..samples {
            let mut times = [0; 2];
            let flip = (sample % 2 == 1) ^ reverse;
            for k in 0..2 {
                let id = k ^ usize::from(flip);
                work.copy_from_slice(source);
                let start = Instant::now();
                if id == 0 {
                    baseline(black_box(&mut work));
                } else {
                    candidate(black_box(&mut work));
                }
                times[id] = start.elapsed().as_nanos();
                assert_eq!(&work, expected);
            }
            println!("{m}\t{INV}\t{cut}\t{sample}\t{}\t{}", times[0], times[1]);
        }
    }
}

fn main() {
    let reverse = std::env::args().any(|arg| arg == "--reverse");
    let mut sizes = [8, 12, 16, 18, 20];
    if reverse {
        sizes.reverse();
    }
    println!("log_size\tinverse\tcut\tsample\tlibrary_ns\tcandidate_ns");
    for m in sizes {
        run::<false>(m, reverse, 11);
        run::<true>(m, reverse, 11);
    }
}

#[test]
fn direct_and_recursive_agree_on_small_dimensions() {
    for m in 0..=13 {
        run::<false>(m, false, 0);
        run::<true>(m, false, 0);
    }
}
