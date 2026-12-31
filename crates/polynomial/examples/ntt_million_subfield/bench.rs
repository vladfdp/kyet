//! Compare every output with the ordinary plan after each single call.
use super::{
    compact::{Packed64, Prepared128, Runtime128},
    lazy::Lazy,
    plan::{Plan64, Plan128},
    quadratic::Split,
};
use kyet_field::{Binary64 as F, Binary128 as G, BinaryField, Field};
use kyet_polynomial::AdditiveNtt;
use std::{hint::black_box, time::Instant};

struct Case<T> {
    m: usize,
    input: Vec<T>,
    expected: Vec<T>,
    rounds: usize,
    reverse: bool,
    sweep: Sweep,
}

impl<T: BinaryField> Case<T> {
    fn new(
        m: usize,
        encode: impl Fn(u128) -> T,
        plan: AdditiveNtt<T>,
        rounds: usize,
        reverse: bool,
        sweep: Sweep,
    ) -> Self {
        let mut state = 0x5baffed59c855374u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            u128::from(state)
        };
        let mut input = (0..1 << m)
            .map(|_| encode(next() ^ (next() << 64)))
            .collect::<Vec<_>>();
        input[0] = encode(0);
        input[1] = encode(u128::MAX);
        let mut expected = input.clone();
        plan.forward(&mut expected).unwrap();
        Self {
            m,
            input,
            expected,
            rounds,
            reverse,
            sweep,
        }
    }

    fn compare<const N: usize>(
        &self,
        group: &str,
        tile: usize,
        r: usize,
        methods: [&str; N],
        cost: [(usize, u128); N],
        mut call: impl FnMut(usize, &mut [T]),
    ) {
        let mut work = self.input.clone();
        let mut rows = Vec::with_capacity(self.rounds * N);
        for round in 0..=self.rounds {
            for pos in 0..N {
                let i = if self.reverse { N - 1 - pos } else { pos };
                let id = (i + round) % N;
                work.copy_from_slice(&self.input);
                let start = Instant::now();
                call(id, black_box(&mut work));
                black_box(&work);
                let ns = start.elapsed().as_nanos();
                if let Some((j, (x, y))) = work
                    .iter()
                    .zip(&self.expected)
                    .enumerate()
                    .find(|(_, (x, y))| x != y)
                {
                    panic!(
                        "{} m={} {} tile={tile} r={r} at {j}, {x:?} vs {y:?}",
                        T::DEGREE,
                        self.m,
                        methods[id]
                    );
                }
                if round > 0 {
                    rows.push((round, pos, id, ns));
                }
            }
        }
        for (round, pos, id, ns) in rows {
            let name = methods[id];
            let (bytes, setup) = cost[id];
            // Borrowed library tables have no public payload accessor.
            let bytes = if name == "library" {
                "NA".to_string()
            } else {
                bytes.to_string()
            };
            println!(
                "{}\t{}\t{group}\t{tile}\t{r}\t{name}\t{bytes}\t{setup}\t{round}\t{pos}\t{ns}",
                T::DEGREE,
                1usize << self.m
            );
        }
    }

    fn compact_cases(&self) -> Vec<(usize, usize)> {
        let grid: (&[usize], &[usize]) = match self.sweep {
            Sweep::Small => (&[8, 10, 12], &[8, 9, 10]),
            Sweep::Scan => (
                &[4, 8, 10, 12, 14, 20],
                &[1, 4, 6, 7, 8, 9, 10, 11, 12, 15, 17],
            ),
            Sweep::Tight => (&[8, 10, 12, 14], &[7, 8, 9, 10, 11]),
            _ => (&[], &[]),
        };
        let mut cases = Vec::new();
        for t in (4..=self.m).step_by(2) {
            for r in 1..self.m - 2 {
                if self.sweep == Sweep::All || (grid.0.contains(&t) && grid.1.contains(&r)) {
                    cases.push((t, r));
                }
            }
        }
        if self.reverse {
            cases.reverse();
        }
        cases
    }

    fn extra(&self) -> bool {
        matches!(self.sweep, Sweep::Scan | Sweep::All | Sweep::Others)
    }

    fn order(&self, mut cases: Vec<usize>) -> Vec<usize> {
        cases.retain(|&t| t <= self.m);
        if self.reverse {
            cases.reverse();
        }
        cases
    }
}

fn prepare<P>(build: impl FnOnce() -> P, bytes: impl FnOnce(&P) -> usize) -> (P, (usize, u128)) {
    let start = Instant::now();
    let plan = black_box(build());
    let ns = start.elapsed().as_nanos();
    let cost = (bytes(&plan), ns);
    (plan, cost)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sweep {
    All,
    Small,
    Scan,
    Tight,
    Others,
}

fn binary64(m: usize, rounds: usize, reverse: bool, sweep: Sweep) {
    let c = Case::new(
        m,
        |v| F::from_bits(v as u64).unwrap(),
        AdditiveNtt::<F>::cantor(m, F::ZERO).unwrap(),
        rounds,
        reverse,
        sweep,
    );
    let (mut baseline, old) = prepare(|| Plan64::new(m, F::ZERO), Plan64::bytes);
    let domain = AdditiveNtt::<F>::cantor(m, F::ZERO).unwrap();
    let (library, lib) = prepare(|| domain.prepare_radix4(), |_| 0);
    for (t, r) in c.compact_cases() {
        let (flat, a) = prepare(|| Packed64::new(m, t, m - 2), Packed64::bytes);
        let (split, b) = prepare(|| Packed64::new(m, t, r), Packed64::bytes);
        c.compare(
            "tables",
            t,
            r,
            ["legacy", "packed-flat", "packed-split", "library"],
            [old, a, b, lib],
            |i, x| match i {
                0 => baseline.forward(x),
                1 => flat.forward(x),
                2 => split.forward(x),
                _ => library.forward(x).unwrap(),
            },
        );
    }
    if c.extra() {
        for t in c.order((2..=m).step_by(2).collect()) {
            let (mut lazy, a) = prepare(|| Lazy::new(m, t), Lazy::bytes);
            c.compare(
                "lanes",
                t,
                0,
                ["legacy", "lazy", "fused", "library"],
                [old, a, a, lib],
                |i, x| match i {
                    0 => baseline.forward(x),
                    1 => lazy.run(x),
                    2 => lazy.fused(x),
                    _ => library.forward(x).unwrap(),
                },
            );
        }
    }
}

fn binary128(m: usize, rounds: usize, reverse: bool, sweep: Sweep) {
    let c = Case::new(
        m,
        |v| G::from_bits(v).unwrap(),
        AdditiveNtt::<G>::cantor(m, G::ZERO).unwrap(),
        rounds,
        reverse,
        sweep,
    );
    let (mut baseline, old) = prepare(|| Plan128::new(m, G::ZERO), Plan128::bytes);
    let domain = AdditiveNtt::<G>::cantor(m, G::ZERO).unwrap();
    let (library, lib) = prepare(|| domain.prepare_radix4(), |_| 0);
    for (t, r) in c.compact_cases() {
        let (flat, a) = prepare(|| Prepared128::new(m, t, m - 2), Prepared128::bytes);
        let (raw, b) = prepare(|| Runtime128::new(m, t, m - 2), Runtime128::bytes);
        let (split, d) = prepare(|| Prepared128::new(m, t, r), Prepared128::bytes);
        let (short, e) = prepare(|| Runtime128::new(m, t, r), Runtime128::bytes);
        c.compare(
            "tables",
            t,
            r,
            [
                "legacy",
                "column-flat",
                "runtime-flat",
                "column-split",
                "runtime-split",
                "library",
            ],
            [old, a, b, d, e, lib],
            |i, x| match i {
                0 => baseline.forward(x),
                1 => flat.forward(x),
                2 => raw.forward(x),
                3 => split.forward(x),
                4 => short.forward(x),
                _ => library.forward(x).unwrap(),
            },
        );
    }
    if c.extra() {
        for t in c.order(vec![0, 8, 10, 12, 16, 20]) {
            let (mut public, a) = prepare(|| Split::new(m, t, false), Split::bytes);
            let (mut shuffle, b) = prepare(|| Split::new(m, t, true), Split::bytes);
            c.compare(
                "quadratic",
                t,
                0,
                ["legacy", "public", "shuffle", "library"],
                [old, a, b, lib],
                |i, x| match i {
                    0 => baseline.forward(x),
                    1 => public.run(x),
                    2 => shuffle.run(x),
                    _ => library.forward(x).unwrap(),
                },
            );
        }
    }
}

/// Parses the experiment options and writes one TSV line per measured transform.
pub(super) fn campaign() {
    let mut args = std::env::args().skip(1);
    let rounds = args.next().map(|s| s.parse().unwrap()).unwrap_or(9);
    let m = args.next().map(|s| s.parse().unwrap()).unwrap_or(20);
    assert!((4..=20).contains(&m));
    let reverse = match args.next().as_deref() {
        Some("forward") | None => false,
        Some("reverse") => true,
        _ => panic!("supply forward or reverse"),
    };
    let sweep = match args.next().as_deref() {
        None | Some("scan") => Sweep::Scan,
        Some("small") => Sweep::Small,
        Some("tight") => Sweep::Tight,
        Some("others") => Sweep::Others,
        Some("all") => Sweep::All,
        _ => panic!("supply scan, small, tight, others or all"),
    };
    assert!(args.next().is_none());
    println!("bits\tpoints\tgroup\ttile\tlow_bits\tmethod\tbytes\tsetup_ns\tround\tposition\tns");
    if reverse {
        binary128(m, rounds, reverse, sweep);
    }
    binary64(m, rounds, reverse, sweep);
    if !reverse {
        binary128(m, rounds, reverse, sweep);
    }
}

#[test]
fn all_tile_splits() {
    for m in 4..=13 {
        binary64(m, 0, false, Sweep::All);
        binary128(m, 0, false, Sweep::All);
    }
}

// Literal products over all lower spans, independent of the recurrence used by
// both the library and the optimized plans. Each column is one basis function.
#[cfg(test)]
fn direct_matrix<T: BinaryField>(basis: &[T]) -> Vec<Vec<T>> {
    let n = 1 << basis.len();
    let pts = (0..n)
        .map(|i| {
            let mut x = T::ZERO;
            for (k, &b) in basis.iter().enumerate() {
                if i & (1 << k) != 0 {
                    x += b;
                }
            }
            x
        })
        .collect::<Vec<_>>();
    let mut cols = vec![vec![T::ONE; n]; n];
    for (i, &beta) in basis.iter().enumerate() {
        let vanishes = |x: T| pts[..1 << i].iter().fold(T::ONE, |v, &p| v * (x + p));
        let scale = vanishes(beta).try_inverse().unwrap();
        for (j, col) in cols.iter_mut().enumerate() {
            if j & (1 << i) != 0 {
                for (v, &p) in col.iter_mut().zip(&pts) {
                    *v *= vanishes(p) * scale;
                }
            }
        }
    }
    cols
}

#[test]
fn literal_product_basis() {
    let packed = Packed64::new(6, 4, 2);
    let mut lazy = Lazy::new(6, 4);
    for (j, col) in direct_matrix(&F::CANTOR_BASIS[..6]).iter().enumerate() {
        let mut input = [F::ZERO; 64];
        input[j] = F::ONE;
        let mut x = input;
        packed.forward(&mut x);
        assert_eq!(&x[..], col.as_slice());
        x = input;
        lazy.fused(&mut x);
        assert_eq!(&x[..], col.as_slice());
    }
    let prepared = Prepared128::new(6, 4, 2);
    let runtime = Runtime128::new(6, 4, 2);
    let mut split = Split::new(6, 4, true);
    for (j, col) in direct_matrix(&G::CANTOR_BASIS[..6]).iter().enumerate() {
        let mut input = [G::ZERO; 64];
        input[j] = G::ONE;
        let mut x = input;
        prepared.forward(&mut x);
        assert_eq!(&x[..], col.as_slice());
        x = input;
        runtime.forward(&mut x);
        assert_eq!(&x[..], col.as_slice());
        x = input;
        split.run(&mut x);
        assert_eq!(&x[..], col.as_slice());
    }
}
