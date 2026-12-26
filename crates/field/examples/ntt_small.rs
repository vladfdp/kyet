//! Additive transforms on interleaved Tower8 and Tower16 columns.
//!
//! The lookup variants in this experiment are for **public inputs only**.
//! Reproduce or inspect the measurements in reports/additive-ntt/small.md.

use kyet_field::{BinaryField, Tower8, Tower16, TowerButterflies};
use std::{hint::black_box, time::Instant};

trait Small: BinaryField {
    /// Returns the element with these native coordinates, truncated to the field width.
    fn word(bits: usize) -> Self;
    /// Returns the native coordinates.
    fn index(self) -> usize;
    /// Applies a butterfly with one of the compact byte maps.
    fn shuffle<const INV: bool>(a: &mut [Self], b: &mut [Self], t: Self, table: &TowerButterflies);
}

impl Small for Tower8 {
    fn word(bits: usize) -> Self {
        Self::from_bits(bits as u8).unwrap()
    }
    fn index(self) -> usize {
        self.to_bits().into()
    }
    fn shuffle<const INV: bool>(a: &mut [Self], b: &mut [Self], t: Self, table: &TowerButterflies) {
        if INV {
            table.inverse8(a, b, t);
        } else {
            table.forward8(a, b, t);
        }
    }
}

impl Small for Tower16 {
    fn word(bits: usize) -> Self {
        Self::from_bits(bits as u16).unwrap()
    }
    fn index(self) -> usize {
        self.to_bits().into()
    }
    fn shuffle<const INV: bool>(a: &mut [Self], b: &mut [Self], t: Self, table: &TowerButterflies) {
        if INV {
            table.inverse16(a, b, t);
        } else {
            table.forward16(a, b, t);
        }
    }
}

struct Logs<F> {
    log: Vec<u16>,
    exp: Vec<F>,
}

impl<F: Small> Logs<F> {
    // All nonzero orders here divide 255 or 65535, both square-free.
    fn new() -> Self {
        let period: usize = (1 << F::DEGREE) - 1;
        let generator = (2..=period)
            .map(F::word)
            .find(|&x| {
                [3, 5, 17, 257]
                    .iter()
                    .all(|&p| !period.is_multiple_of(p) || !x.pow((period / p) as u128).is_one())
            })
            .unwrap();
        let mut log = vec![0; period + 1];
        let mut exp = Vec::with_capacity(period * 2);
        let mut x = F::ONE;
        for i in 0..period {
            exp.push(x);
            log[x.index()] = i as u16;
            x *= generator;
        }
        exp.extend_from_within(..);
        Self { log, exp }
    }
}

// A full byte-product table for direct public-input lookup.
struct Bytes {
    rows: Vec<[u8; 256]>,
}

impl Bytes {
    fn new() -> Self {
        let mut rows = vec![[0u8; 256]; 256];
        // Expand both arguments from their eight bit columns.
        for bit in 0..8 {
            let mut row = [0u8; 256];
            for col in 0..8 {
                let t = (Tower8::word(1 << bit) * Tower8::word(1 << col)).to_bits();
                for i in 0..1 << col {
                    row[i + (1 << col)] = row[i] ^ t;
                }
            }
            let (low, high) = rows.split_at_mut(1 << bit);
            for (a, b) in low.iter().zip(high) {
                for j in 0..256 {
                    b[j] = a[j] ^ row[j];
                }
            }
        }
        Self { rows }
    }

    fn apply_public<const INV: bool, F: Small>(&self, a: &mut [F], b: &mut [F], t: F) {
        let (u, v) = (t.index() & 255, t.index() >> 8);
        let x = &self.rows[u];
        if F::DEGREE == 8 {
            pairs::<INV, _>(a, b, |hi| F::word(x[hi.index()].into()));
        } else if v == 0 {
            pairs::<INV, _>(a, b, |hi| {
                let (p, q) = (hi.index() & 255, hi.index() >> 8);
                F::word(x[p] as usize | ((x[q] as usize) << 8))
            });
        } else {
            // Z² = 1 + zZ, where z has coordinate word 16 in Tower8.
            // Multiplication by u+vZ is the matrix [[u,v],[v,u+zv]].
            let y = &self.rows[v];
            let z = &self.rows[u ^ y[16] as usize];
            pairs::<INV, _>(a, b, |hi| {
                let (p, q) = (hi.index() & 255, hi.index() >> 8);
                let r = x[p] ^ y[q];
                let s = y[p] ^ z[q];
                F::word(r as usize | ((s as usize) << 8))
            });
        }
    }
}

#[inline]
fn pairs<const INV: bool, F: Small>(a: &mut [F], b: &mut [F], multiply: impl Fn(F) -> F) {
    for (lo, hi) in a.iter_mut().zip(b) {
        if INV {
            *hi += *lo;
        }
        *lo += multiply(*hi);
        if !INV {
            *hi += *lo;
        }
    }
}

fn rows<F: Small>(m: usize, mut shift: F) -> Vec<Vec<F>> {
    assert!((1..=F::DEGREE).contains(&m));
    let mut basis: Vec<_> = (0..m).map(|i| F::word(1 << i)).collect();
    let mut rows = Vec::new();
    for i in 0..m {
        let d = basis[i];
        let inv = d.try_inverse().unwrap();
        let mut row = vec![shift * inv];
        for x in &mut basis[i + 1..] {
            let w = *x * inv;
            for k in 0..row.len() {
                row.push(row[k] + w);
            }
            *x *= *x + d;
        }
        rows.push(row);
        shift *= shift + d;
    }
    rows
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Method {
    Native,
    LogPublic,
    BytePublic,
    Shuffle,
    HybridPublic,
    Padded,
}

fn methods(width: usize) -> &'static [Method] {
    use Method::*;
    if cfg!(all(
        target_arch = "aarch64",
        target_feature = "neon",
        target_endian = "little"
    )) {
        if width.is_multiple_of(16) {
            &[Native, LogPublic, BytePublic, Shuffle]
        } else {
            &[Native, LogPublic, BytePublic, Shuffle, HybridPublic, Padded]
        }
    } else {
        &[Native, LogPublic, BytePublic]
    }
}

// One twiddle applies to every column in the two half-blocks. All methods
// share the zero/one shortcuts and visit each node in the same order.
fn transform<const INV: bool, F: Small>(
    data: &mut [F],
    rows: &[Vec<F>],
    width: usize,
    apply: impl Fn(&mut [F], &mut [F], F),
) {
    for step in 0..rows.len() {
        let level = if INV { step } else { rows.len() - step - 1 };
        let half = width << level;
        for (block, &t) in data.chunks_exact_mut(half * 2).zip(&rows[level]) {
            let (a, b) = block.split_at_mut(half);
            if t.is_zero() {
                for (x, y) in a.iter().zip(b) {
                    *y += *x;
                }
            } else if t.is_one() {
                pairs::<INV, _>(a, b, |x| x);
            } else {
                apply(a, b, t);
            }
        }
    }
}

// Pack a short power-of-two half-block into one register, avoiding
// input-indexed lookup even in the final narrow stages.
#[inline]
fn padded<const INV: bool, const N: usize, F: Small>(
    a: &mut [F],
    b: &mut [F],
    t: F,
    compact: &TowerButterflies,
) {
    let mut x = [F::ZERO; 16];
    let mut y = [F::ZERO; 16];
    x[..N].copy_from_slice(a);
    y[..N].copy_from_slice(b);
    F::shuffle::<INV>(&mut x, &mut y, t, compact);
    a.copy_from_slice(&x[..N]);
    b.copy_from_slice(&y[..N]);
}

struct Tables<F> {
    logs: Logs<F>,
    bytes: Bytes,
    compact: TowerButterflies,
}

impl<F: Small> Tables<F> {
    fn new() -> Self {
        Self {
            logs: Logs::new(),
            bytes: Bytes::new(),
            compact: TowerButterflies::new(),
        }
    }

    fn run<const INV: bool>(&self, method: Method, data: &mut [F], tw: &[Vec<F>], width: usize) {
        use Method::*;
        match method {
            Native => {
                transform::<INV, _>(data, tw, width, |a, b, t| pairs::<INV, _>(a, b, |h| h * t))
            }
            LogPublic => transform::<INV, _>(data, tw, width, |a, b, t| {
                let base = self.logs.log[t.index()] as usize;
                pairs::<INV, _>(a, b, |h| {
                    if h.is_zero() {
                        F::ZERO
                    } else {
                        self.logs.exp[base + self.logs.log[h.index()] as usize]
                    }
                });
            }),
            BytePublic => transform::<INV, _>(data, tw, width, |a, b, t| {
                self.bytes.apply_public::<INV, _>(a, b, t)
            }),
            Padded => transform::<INV, _>(data, tw, width, |a, b, t| match a.len() {
                1 => padded::<INV, 1, _>(a, b, t, &self.compact),
                2 => padded::<INV, 2, _>(a, b, t, &self.compact),
                4 => padded::<INV, 4, _>(a, b, t, &self.compact),
                8 => padded::<INV, 8, _>(a, b, t, &self.compact),
                _ => F::shuffle::<INV>(a, b, t, &self.compact),
            }),
            Shuffle | HybridPublic => transform::<INV, _>(data, tw, width, |a, b, t| {
                if a.len().is_multiple_of(16) {
                    F::shuffle::<INV>(a, b, t, &self.compact);
                } else if method == HybridPublic {
                    self.bytes.apply_public::<INV, _>(a, b, t)
                } else {
                    pairs::<INV, _>(a, b, |h| h * t);
                }
            }),
        }
    }
}

// A fixed stream for every method, with regular zero and all-ones inputs.
fn data<F: Small>(size: usize) -> Vec<F> {
    let mut x = 0xffc7_451a_8e63_019bu64;
    (0..size)
        .map(|i| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            F::word(match i % 257 {
                0 => 0,
                1 => usize::MAX,
                _ => x as usize,
            })
        })
        .collect()
}

fn check<F: Small>(tables: &Tables<F>, tw: &[Vec<F>], width: usize, input: &[F]) {
    let mut expected = input.to_vec();
    tables.run::<false>(Method::Native, &mut expected, tw, width);
    for &method in methods(width) {
        let mut actual = input.to_vec();
        tables.run::<false>(method, &mut actual, tw, width);
        assert!(actual == expected, "forward mismatch, {method:?}");
        tables.run::<true>(method, &mut actual, tw, width);
        assert!(actual == input, "inverse mismatch, {method:?}");
    }
}

const SAMPLES: usize = 11;

fn record<F: Small>(
    op: &str,
    m: usize,
    width: usize,
    method: &str,
    samples: &[u128],
    base: &[u128],
) {
    let mut times = samples.to_vec();
    times.sort_unstable();
    let mut ratios = samples
        .iter()
        .zip(base)
        .map(|(&ns, &b)| b * 1_000_000 / ns)
        .collect::<Vec<_>>();
    ratios.sort_unstable();
    print!(
        "{op}\t{}\t{m}\t{width}\t{method}\t{}\t{:.6}",
        F::DEGREE,
        times[SAMPLES / 2],
        ratios[SAMPLES / 2] as f64 / 1e6
    );
    for t in samples {
        print!("\t{t}");
    }
    println!();
}

fn setup<F: Small, T>(name: &str, m: usize, build: impl Fn() -> T) {
    let mut samples = [0; SAMPLES];
    drop(black_box(build()));
    for t in &mut samples {
        let start = Instant::now();
        drop(black_box(build()));
        *t = start.elapsed().as_nanos();
    }
    record::<F>("setup", m, 0, name, &samples, &samples);
}

fn measure<const INV: bool, F: Small>(
    tables: &Tables<F>,
    tw: &[Vec<F>],
    width: usize,
    source: &[F],
    reverse: bool,
) {
    let m = tw.len();
    let repeats = 65536usize.div_ceil(m * source.len());
    let mut work = source.repeat(repeats);
    let mut samples = vec![Vec::with_capacity(SAMPLES); methods(width).len()];
    for pass in 0..SAMPLES {
        for j in 0..methods(width).len() {
            let k = (pass + j) % methods(width).len();
            let index = if reverse {
                methods(width).len() - 1 - k
            } else {
                k
            };
            let method = methods(width)[index];
            for v in work.chunks_exact_mut(source.len()) {
                v.copy_from_slice(source);
            }
            let start = Instant::now();
            for v in black_box(&mut work).chunks_exact_mut(source.len()) {
                tables.run::<INV>(method, v, tw, width);
            }
            black_box(&work);
            samples[index].push(start.elapsed().as_nanos() / repeats as u128);
        }
    }
    for (i, method) in methods(width).iter().enumerate() {
        record::<F>(
            if INV { "inverse" } else { "forward" },
            m,
            width,
            &format!("{method:?}"),
            &samples[i],
            &samples[0],
        );
    }
}

fn campaign<F: Small>(sizes: &[(usize, usize)], reverse: bool) {
    setup::<F, _>("logs", 0, Logs::<F>::new);
    setup::<F, _>("bytes", 0, Bytes::new);
    if size_of::<TowerButterflies>() != 0 {
        setup::<F, _>("compact", 0, TowerButterflies::new);
    }
    let tables = Tables::<F>::new();
    let shift = F::word(0xb6a7);
    for k in 0..sizes.len() {
        let (m, width) = sizes[if reverse { sizes.len() - 1 - k } else { k }];
        if width == 1 {
            setup::<F, _>("twiddles", m, || rows(m, black_box(shift)));
        }
        let tw = rows(m, shift);
        let source = data(width << m);
        check(&tables, &tw, width, &source);
        measure::<false, _>(&tables, &tw, width, &source, reverse);
        measure::<true, _>(&tables, &tw, width, &source, reverse);
    }
}

fn main() {
    let reverse = std::env::args().any(|a| a == "--reverse");
    print!("op\tbits\tlog_n\twidth\tmethod\tmedian_ns\tspeedup");
    for i in 1..=SAMPLES {
        print!("\tns_{i}");
    }
    println!();
    let byte = [(8, 1), (8, 16), (8, 64), (8, 256)];
    let word = [
        (8, 1),
        (8, 16),
        (12, 1),
        (12, 16),
        (12, 64),
        (16, 1),
        (16, 16),
    ];
    if reverse {
        campaign::<Tower16>(&word, true);
        campaign::<Tower8>(&byte, true);
    } else {
        campaign::<Tower8>(&byte, false);
        campaign::<Tower16>(&word, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kyet_field::Field;

    fn basis_check<F: Small>() {
        let tables = Tables::<F>::new();
        let data = data(16);
        for shift in [F::ZERO, F::word(3), F::word(0xb6a7)] {
            let tw = rows(4, shift);
            let mut values = data.clone();
            tables.run::<false>(Method::Native, &mut values, &tw, 1);
            for (j, &value) in values.iter().enumerate() {
                let x = shift + F::word(j);
                let mut weights = vec![F::ONE];
                for h in [1, 2, 4, 8] {
                    let s = |z: F| (0..h).fold(F::ONE, |p, k| p * (z + F::word(k)));
                    let w = s(x) / s(F::word(h));
                    for i in 0..h {
                        weights.push(weights[i] * w);
                    }
                }
                let expected = data
                    .iter()
                    .zip(weights)
                    .fold(F::ZERO, |z, (&c, w)| z + c * w);
                assert_eq!(expected, value);
            }
            for width in [1, 3, 8, 16, 17, 32] {
                check(&tables, &tw, width, &super::data(width * 16));
            }
        }
        // Verify that the log table covers every nonzero word exactly once.
        for i in 1..1usize << F::DEGREE {
            let k = tables.logs.log[i] as usize;
            assert_eq!(tables.logs.exp[k], F::word(i));
        }
    }

    #[test]
    fn direct_products_and_every_log_entry() {
        basis_check::<Tower8>();
        basis_check::<Tower16>();
    }

    fn check_factor<F: Small>(tables: &Tables<F>, t: F, factors: &[F]) {
        let mut input = vec![F::ZERO; factors.len()];
        input.extend_from_slice(factors);
        let mut expected = input.clone();
        let (a, b) = expected.split_at_mut(factors.len());
        pairs::<false, _>(a, b, |x| x * t);
        let tw = [vec![t]];
        for &method in methods(factors.len()) {
            let mut actual = input.clone();
            tables.run::<false>(method, &mut actual, &tw, factors.len());
            assert!(actual == expected, "{method:?}, factor={t:?}");
            tables.run::<true>(method, &mut actual, &tw, factors.len());
            assert_eq!(actual, input);
        }
    }

    #[test]
    fn quadratic_products_and_exhaustive_byte_pairs() {
        let byte = Tables::<Tower8>::new();
        let values = (0..256).map(Tower8::word).collect::<Vec<_>>();
        for &t in &values {
            check_factor(&byte, t, &values);
        }
        let word = Tables::<Tower16>::new();
        let mut factors = (0..16).map(|i| Tower16::word(1 << i)).collect::<Vec<_>>();
        // Exhaust all 16-bit factors on the complete binary coordinate basis.
        for bits in 0..=u16::MAX {
            check_factor(&word, Tower16::from_bits(bits).unwrap(), &factors);
        }
        factors.extend([Tower16::ZERO, Tower16::ONE, Tower16::word(65535)]);
        factors.extend(data::<Tower16>(13));
        for &t in &factors {
            check_factor(&word, t, &factors);
        }
        for width in [1, 16] {
            check(
                &word,
                &rows(12, Tower16::word(0xbd06)),
                width,
                &data(4096 * width),
            );
        }
    }
}
