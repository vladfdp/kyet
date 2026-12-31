//! Scheduling experiments for complete normalized transforms on the Cantor prefix.
//!
//! Build and run with the parallel feature. Arguments are field bits, log size,
//! worker count, sweep, rounds, direction and order (0 ascending, 1 reversed).
use kyet_field::{Binary64, Binary128, BinaryField, Field};
use kyet_polynomial::AdditiveNtt;
use rayon::prelude::*;
use std::hint::black_box;
use std::time::Instant;

trait Scalar: BinaryField + Send + Sync {
    fn domain(log: usize) -> AdditiveNtt<Self>;
    fn word(x: u128) -> Self;
    fn layer<const INV: bool>(data: &mut [Self], f: &[[Self; 2]], d: Self);
    fn stripe<const INV: bool>(cols: [&mut [Self]; 4], f: [Self; 2], d: Self);
}
macro_rules! scalar {
    ($f:ty) => {
        impl Scalar for $f {
            fn domain(log: usize) -> AdditiveNtt<Self> {
                AdditiveNtt::<Self>::cantor(log, Self::ZERO).unwrap()
            }
            fn word(x: u128) -> Self {
                Self::from_bits(x as _).unwrap()
            }
            #[inline]
            fn layer<const INV: bool>(data: &mut [Self], f: &[[Self; 2]], d: Self) {
                if INV {
                    Self::radix4_inverse(data, f, d)
                } else {
                    Self::radix4_forward(data, f, d)
                }
            }
            #[inline]
            fn stripe<const INV: bool>(cols: [&mut [Self]; 4], f: [Self; 2], d: Self) {
                if INV {
                    Self::radix4_inverse_columns(cols, f, d)
                } else {
                    Self::radix4_forward_columns(cols, f, d)
                }
            }
        }
    };
}
scalar!(Binary64);
scalar!(Binary128);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Walk {
    Flat,
    Barrier,
    Stripe,
    Gather,
    Serial,
    Native,
}
#[derive(Clone, Copy, Debug)]
struct Config {
    walk: Walk,
    outer: usize,
    grain: usize,
    tile: usize,
}

struct Schedule<F> {
    rows: Vec<Vec<[F; 2]>>,
    delta: F,
}
fn quarters<T>(x: &mut [T]) -> [&mut [T]; 4] {
    let n = x.len() / 4;
    let (a, b) = x.split_at_mut(2 * n);
    let (c, d) = a.split_at_mut(n);
    let (e, f) = b.split_at_mut(n);
    [c, d, e, f]
}
impl<F: Scalar> Schedule<F> {
    fn new(domain: &AdditiveNtt<F>) -> Self {
        let basis = domain.basis();
        let delta = basis[1];
        // The Cantor chain lowers by one per normalized layer.
        let rows = (0..basis.len() / 2)
            .map(|p| {
                let mut row = vec![[F::ZERO; 2]; domain.size() >> (2 * p + 2)];
                for k in 0..row.len().ilog2() as usize {
                    let (lo, hi) = row.split_at_mut(1 << k);
                    for (src, out) in lo.iter().zip(hi) {
                        *out = [src[0] + basis[k + 1], src[1] + basis[k + 2]];
                    }
                }
                row
            })
            .collect();
        Self { rows, delta }
    }
    fn inner<const INV: bool>(&self, data: &mut [F], start: usize, tile: usize) {
        let log = data.len().ilog2() as usize;
        let tile = log.min(tile);
        let part = |slice: &mut [F], offset: usize, lo: usize, hi: usize| {
            for j in (lo..hi).step_by(2) {
                let k = if INV { j } else { hi - 2 - (j - lo) };
                let first = offset >> (k + 2);
                F::layer::<INV>(
                    slice,
                    &self.rows[k / 2][first..][..slice.len() >> (k + 2)],
                    self.delta,
                );
            }
        };
        if !INV {
            part(data, start, tile, log);
        }
        for (i, slice) in data.chunks_exact_mut(1 << tile).enumerate() {
            part(slice, start + (i << tile), 0, tile)
        }
        if INV {
            part(data, start, tile, log);
        }
    }
    fn stages<const INV: bool>(&self, data: &mut [F], end: usize, grain: usize) {
        let log = data.len().ilog2() as usize;
        for j in (end..log).step_by(2) {
            let k = if INV { j } else { log - 2 - (j - end) };
            data.par_chunks_mut(4 << k)
                .zip(&self.rows[k / 2])
                .for_each(|(chunk, &map)| {
                    let [a, b, c, d] = quarters(chunk);
                    (
                        a.par_chunks_mut(grain),
                        b.par_chunks_mut(grain),
                        c.par_chunks_mut(grain),
                        d.par_chunks_mut(grain),
                    )
                        .into_par_iter()
                        .for_each(|(a, b, c, d)| F::stripe::<INV>([a, b, c, d], map, self.delta));
                });
        }
    }
    fn columns<const R: usize, const INV: bool>(
        &self,
        mut cols: [&mut [F]; R],
        grain: usize,
        gather: bool,
    ) {
        let len = cols[0].len();
        if len > grain {
            let right = std::array::from_fn(|i| cols[i].split_off_mut(len / 2..).unwrap());
            rayon::join(
                || self.columns::<R, INV>(cols, grain, gather),
                || self.columns::<R, INV>(right, grain, gather),
            );
            return;
        }
        let count = R.ilog2() as usize / 2;
        let layers = &self.rows[self.rows.len() - count..];
        if gather {
            let mut scratch = Vec::with_capacity(R * len);
            for src in cols.iter() {
                scratch.extend_from_slice(src);
            }
            for j in 0..count {
                let i = if INV { j } else { count - j - 1 };
                F::layer::<INV>(&mut scratch, &layers[i], self.delta);
            }
            for (dst, s) in cols.iter_mut().zip(scratch.chunks_exact(len)) {
                dst.copy_from_slice(s);
            }
            return;
        }
        for j in 0..count {
            let i = if INV { j } else { count - j - 1 };
            for (block, &map) in cols.chunks_exact_mut(4 << (2 * i)).zip(&layers[i]) {
                let [a, b, c, d] = quarters(block);
                for (((w, x), y), z) in a.iter_mut().zip(b).zip(c).zip(d) {
                    F::stripe::<INV>([w, x, y, z], map, self.delta)
                }
            }
        }
    }
    fn run<const INV: bool>(&self, data: &mut [F], cfg: Config) {
        let log = data.len().ilog2() as usize;
        if cfg.walk == Walk::Serial {
            self.inner::<INV>(data, 0, cfg.tile);
            return;
        }
        let end = log - cfg.outer;
        let outer = |values: &mut [F]| {
            if cfg.outer == 0 {
                return;
            }
            if cfg.walk == Walk::Barrier {
                self.stages::<INV>(values, end, 1 << cfg.grain);
                return;
            }
            let mut chunks = values.chunks_exact_mut(1 << end);
            macro_rules! launch {
                ($r:literal) => {
                    self.columns::<$r, INV>(
                        std::array::from_fn(|_| chunks.next().unwrap()),
                        1 << cfg.grain,
                        cfg.walk == Walk::Gather,
                    )
                };
            }
            match cfg.outer {
                2 => launch!(4),
                4 => launch!(16),
                6 => launch!(64),
                8 => launch!(256),
                _ => unreachable!(),
            }
        };
        if !INV {
            outer(data)
        }
        let inner = |slice: &mut [F], offset: usize| self.inner::<INV>(slice, offset, cfg.tile);
        if cfg.walk == Walk::Flat {
            for j in 0..log / 2 {
                let i = if INV { j } else { log / 2 - j - 1 };
                let len = (4 << (2 * i)).max(1 << cfg.grain);
                if 2 * i + 2 > cfg.grain {
                    data.par_chunks_mut(len)
                        .zip(&self.rows[i])
                        .for_each(|(chunk, &map)| {
                            let [a, b, c, d] = quarters(chunk);
                            (
                                a.par_chunks_mut(1 << cfg.grain),
                                b.par_chunks_mut(1 << cfg.grain),
                                c.par_chunks_mut(1 << cfg.grain),
                                d.par_chunks_mut(1 << cfg.grain),
                            )
                                .into_par_iter()
                                .for_each(|(a, b, c, d)| {
                                    F::stripe::<INV>([a, b, c, d], map, self.delta)
                                });
                        })
                } else {
                    data.par_chunks_mut(len)
                        .zip(self.rows[i].par_chunks(len >> (2 * i + 2)))
                        .for_each(|(x, f)| F::layer::<INV>(x, f, self.delta))
                }
            }
        } else {
            data.par_chunks_mut(1 << end)
                .enumerate()
                .for_each(|(i, x)| inner(x, i << end));
        }
        if INV {
            outer(data)
        }
    }
}

fn candidates(sweep: &str, log: usize) -> Vec<Config> {
    let mut out = vec![];
    let mut add = |walk, outer, grain, tile| {
        out.push(Config {
            walk,
            outer,
            grain,
            tile,
        })
    };
    if matches!(sweep, "serial" | "smoke") {
        for t in (4..=log).step_by(2) {
            add(Walk::Serial, 0, 0, t);
        }
    }
    if matches!(sweep, "parallel" | "smoke" | "summary") {
        add(Walk::Native, 0, 0, 0);
        for g in [8, 10, 12, 14] {
            if g >= log {
                continue;
            }
            add(Walk::Flat, 0, g, 0);
        }
        for w in [Walk::Barrier, Walk::Stripe, Walk::Gather] {
            for o in [2, 4, 6, 8] {
                if o >= log {
                    continue;
                }
                for g in [5, 7, 9, 11, 13, 15] {
                    if g > log - o || (w == Walk::Gather && g + o > 16) {
                        continue;
                    }
                    if sweep == "summary" && (g != 9 || o < 4) {
                        continue;
                    }
                    add(w, o, g, 12)
                }
            }
        }
    }
    if sweep == "tune" {
        add(Walk::Native, 0, 0, 0);
        for o in [4, 6, 8] {
            if o >= log {
                continue;
            }
            for g in [7, 9, 10, 11, 12] {
                for t in (8..=14.min(log - o)).step_by(2) {
                    add(Walk::Barrier, o, g, t);
                }
            }
        }
        for o in [4, 6] {
            if o >= log {
                continue;
            }
            for g in [6, 8, 10] {
                for t in [10, 14] {
                    add(Walk::Stripe, o, g, t);
                }
            }
        }
    }
    assert!(!out.is_empty(), "unknown sweep");
    out
}
fn benchmark<F: Scalar, const INV: bool>(
    log: usize,
    workers: usize,
    sweep: &str,
    rounds: usize,
    reverse: bool,
) {
    let domain = F::domain(log);
    let plan = Schedule::new(&domain);
    let mut seed = 0x5c31_8b82_14c2_771d_8b13_b515_490a_66ed_u128;
    let mut order = candidates(sweep, log);
    let mut input = vec![F::ZERO; 1 << log];
    let mut data = input.clone();
    let mut expected = input.clone();
    for trial in 0..=rounds {
        for y in &mut input {
            seed ^= seed << 17;
            seed ^= seed >> 5;
            seed ^= seed << 27;
            *y = F::word(seed);
        }
        expected.copy_from_slice(&input);
        if INV {
            domain.inverse(&mut expected).unwrap()
        } else {
            domain.forward(&mut expected).unwrap()
        }
        if trial > 0 {
            let mut z = trial.wrapping_mul(0x875bc7b69a31d30d);
            for i in (1..order.len()).rev() {
                z ^= z << 5;
                z ^= z >> 13;
                z ^= z << 9;
                order.swap(i, z % (i + 1));
            }
        }
        for pos in 0..order.len() {
            let cfg = order[if reverse { order.len() - pos - 1 } else { pos }];
            data.copy_from_slice(&input);
            let start = Instant::now();
            let data = black_box(&mut data[..]);
            if cfg.walk == Walk::Native {
                if INV {
                    domain.inverse_parallel(data).unwrap()
                } else {
                    domain.forward_parallel(data).unwrap()
                }
            } else {
                plan.run::<INV>(data, cfg)
            }
            let ns = start.elapsed().as_nanos();
            if let Some(i) = data.iter().zip(&expected).position(|(a, b)| a != b) {
                panic!("incorrect {cfg:?} at {i}");
            }
            if trial > 0 {
                println!(
                    "{}\t{log}\t{workers}\t{}\t{}\t{trial}\t{pos}\t{:?}\t{}\t{}\t{}\t{ns}",
                    F::DEGREE,
                    u8::from(INV),
                    u8::from(reverse),
                    cfg.walk,
                    cfg.outer,
                    cfg.grain,
                    cfg.tile
                )
            }
        }
    }
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let get = |i: usize| args[i].parse::<usize>().unwrap();
    let (bits, log, workers, sweep, rounds, inv, rev) = (
        get(0),
        get(1),
        get(2),
        args[3].as_str(),
        get(4),
        get(5) != 0,
        get(6) != 0,
    );
    assert!((4..=24).contains(&log) && log.is_multiple_of(2) && workers > 0);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .unwrap();
    println!(
        "bits\tlog_rows\tworkers\tinverse\treverse\tround\tposition\twalk\touter\tgrain\ttile\tns"
    );
    pool.install(|| match (bits, inv) {
        (64, false) => benchmark::<Binary64, false>(log, workers, sweep, rounds, rev),
        (64, true) => benchmark::<Binary64, true>(log, workers, sweep, rounds, rev),
        (128, false) => benchmark::<Binary128, false>(log, workers, sweep, rounds, rev),
        (128, true) => benchmark::<Binary128, true>(log, workers, sweep, rounds, rev),
        _ => panic!("unsupported field"),
    });
}
