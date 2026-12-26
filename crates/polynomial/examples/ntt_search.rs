//! Single-core forward additive NTT schedule search for Binary64.
//!
//! Run in release mode with [--zero] LOG_N SAMPLES SEED [ID ...]. The
//! optional flag selects the unshifted subspace. With no IDs, the
//! entire grid runs. The staged control (ID 0) always runs. See the accompanying
//! report under reports/additive-ntt for the workload, method and results.

#![forbid(unsafe_code)]

use std::{env, hint::black_box, time::Instant};

use kyet_field::{Binary64 as F, Field};

#[path = "ntt_search/kernels.rs"]
mod kernels;

const SHIFT: u64 = 0x816a_5f2d_fc49_e6c2;

fn element(bits: u64) -> F {
    F::from_bits(bits).unwrap()
}

// SplitMix64 for repeatable shuffles. The data stream has its own fixed seed.
fn next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut x = *state;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

struct Row {
    low: Vec<F>,
    high: Vec<F>,
}

impl Row {
    // At a split of K bits the block index b selects low[b % 2^K]
    // and high[b / 2^K]. Only the low part includes the coset shift.
    fn get<const K: usize>(&self, b: usize) -> F {
        if K == 0 {
            self.low[b]
        } else {
            self.low[b & ((1 << K) - 1)] + self.high[b >> K]
        }
    }

    fn from_columns(shift: F, columns: &[F], split: usize) -> Self {
        fn sums(offset: F, basis: &[F]) -> Vec<F> {
            let mut table = vec![offset; 1 << basis.len()];
            for (i, &column) in basis.iter().enumerate() {
                let (src, dst) = table.split_at_mut(1 << i);
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    *d = s + column;
                }
            }
            table
        }

        if split == 0 {
            Self {
                low: sums(shift, columns),
                high: Vec::new(),
            }
        } else {
            let (low, high) = columns.split_at(split.min(columns.len()));
            Self {
                low: sums(shift, low),
                high: sums(F::ZERO, high),
            }
        }
    }
}

// Build the normalized subspace values s_i(z)/s_i(beta_i) at the shift and
// at each remaining basis vector, then expand by GF(2)-linearity.
fn twiddles(log_n: usize, shift: F, split: usize) -> Vec<Row> {
    let mut columns: Vec<_> = (0..log_n).map(|i| element(1 << i)).collect();
    let mut offset = shift;
    let mut rows = Vec::new();
    for i in 0..log_n {
        let pivot = columns[i];
        let inv = pivot.try_inverse().unwrap();
        let rest = &mut columns[i + 1..];
        let normalized: Vec<_> = rest.iter().map(|&x| x * inv).collect();
        rows.push(Row::from_columns(offset * inv, &normalized, split));
        for x in rest {
            *x *= *x + pivot;
        }
        offset *= offset + pivot;
    }
    rows
}

#[derive(Clone, Copy, Debug)]
struct Schedule {
    depth_first: bool,
    block: usize,
    radix: usize,
    unroll: usize,
    leaf: usize,
    split: usize,
    packed: bool,
}

fn grid() -> Vec<Schedule> {
    let mut cases = vec![Schedule {
        depth_first: false,
        block: 0,
        radix: 2,
        unroll: 1,
        leaf: 1,
        split: 0,
        packed: false,
    }];
    for block in [0, 128, 512, 2048, 8192] {
        for depth_first in [false, true] {
            if depth_first && block == 0 {
                continue;
            }
            for radix in [2, 4, 8] {
                for unroll in [1, 2, 4, 8, 16, 32] {
                    // The radix-eight kernel works on one column at a time.
                    if radix == 8 && unroll != 1 {
                        continue;
                    }
                    for leaf in [1, 2, 4, 8, 16] {
                        for split in [0, 4, 8] {
                            cases.push(Schedule {
                                depth_first,
                                block,
                                radix,
                                unroll,
                                leaf,
                                split,
                                packed: false,
                            });
                        }
                    }
                }
            }
        }
    }
    // Packed leaves only differ from full rows when there are at least
    // two levels of twiddles inside each leaf.
    for id in 1..cases.len() {
        let c = cases[id];
        if c.split == 0 && c.leaf >= 4 {
            cases.push(Schedule { packed: true, ..c });
        }
    }
    cases
}

impl Schedule {
    fn plan(self) -> usize {
        if self.packed {
            1 + self.leaf.ilog2() as usize
        } else {
            self.split / 4
        }
    }
}

// Pack the leaf twiddles in breadth-first order, grouping N-1 entries
// per N-point leaf, to remove per-stage bounds checks in the hot loop.
fn all_plans(log_n: usize, shift: F) -> Vec<Vec<Row>> {
    let mut plans: Vec<_> = [0, 4, 8].map(|split| twiddles(log_n, shift, split)).into();
    for leaf in [4usize, 8, 16] {
        let mut rows = twiddles(log_n, shift, 0);
        let levels = leaf.ilog2() as usize;
        let mut packed = Vec::with_capacity((1usize << log_n) / leaf * (leaf - 1));
        for start in (0..1usize << log_n).step_by(leaf) {
            for i in (0..levels).rev() {
                let width = 2 << i;
                packed.extend_from_slice(&rows[i].low[start / width..(start + leaf) / width]);
            }
        }
        for row in &mut rows[..levels] {
            row.low = Vec::new();
        }
        rows[0].low = packed;
        plans.push(rows);
    }
    plans
}

fn time(data: &[F], buffer: &mut [F], rows: &[Row], schedule: Option<Schedule>) -> u128 {
    buffer.copy_from_slice(data);
    let start = Instant::now();
    if let Some(schedule) = schedule {
        kernels::run(black_box(buffer), black_box(rows), schedule);
    } else {
        kernels::staged(black_box(buffer), black_box(rows));
    }
    black_box(buffer);
    start.elapsed().as_nanos()
}

fn median(values: impl Iterator<Item = u128>) -> u128 {
    let mut sorted: Vec<_> = values.collect();
    sorted.sort_unstable();
    (sorted[(sorted.len() - 1) / 2] + sorted[sorted.len() / 2]) / 2
}

fn main() {
    let mut args = env::args().skip(1).peekable();
    let shift = if args.next_if(|s| s == "--zero").is_some() {
        F::ZERO
    } else {
        element(SHIFT)
    };
    let log_n: usize = args.next().expect("LOG_N").parse().unwrap();
    let samples: usize = args.next().expect("SAMPLES").parse().unwrap();
    let mut seed: u64 = args.next().expect("SEED").parse().unwrap();
    assert!((4..=24).contains(&log_n));
    assert!(samples > 0 && samples % 2 == 1, "use an odd sample count");
    let cases = grid();
    let mut ids: Vec<usize> = args.map(|arg| arg.parse().unwrap()).collect();
    if ids.is_empty() {
        ids.extend(0..cases.len());
    } else {
        ids.push(0);
        ids.sort_unstable();
        ids.dedup();
    }
    let n = 1 << log_n;
    let plans = all_plans(log_n, shift);
    let mut data_seed = 0xffc7_451a_8e63_019b;
    let data: Vec<_> = (0..n).map(|_| element(next(&mut data_seed))).collect();
    let mut reference = data.clone();
    kernels::staged(&mut reference, &plans[0]);
    let mut buffer = data.clone();
    let mut timings = vec![Vec::with_capacity(samples); cases.len()];

    for &id in &ids {
        let c = cases[id];
        time(&data, &mut buffer, &plans[c.plan()], (id != 0).then_some(c));
        if let Some(pos) = buffer.iter().zip(&reference).position(|(a, b)| a != b) {
            panic!("case {id} {c:?} mismatch at index {pos}");
        }
    }

    // Shuffle each round, alternate pair order, and include a control vs
    // itself to expose drift. Every timed call starts from a fresh copy.
    for pass in 0..samples {
        for i in (1..ids.len()).rev() {
            ids.swap(i, next(&mut seed) as usize % (i + 1));
        }
        for &id in &ids {
            let c = cases[id];
            let mut measure = |control: bool| {
                let (plan, schedule) = if control || id == 0 {
                    (0, None)
                } else {
                    (c.plan(), Some(c))
                };
                time(&data, &mut buffer, &plans[plan], schedule)
            };
            let control_first = (id + pass) % 2 == 0;
            let first = measure(control_first);
            let second = measure(!control_first);
            timings[id].push(if control_first {
                (second, first)
            } else {
                (first, second)
            });
        }
    }

    print!(
        "log_n\tid\torder\tblock\tradix\tunroll\tleaf\tsplit\tpacked\twords\tmedian_ns\tcontrol_ns\tspeedup"
    );
    for i in 1..=samples {
        print!("\tns_{i}\tcontrol_{i}");
    }
    println!();
    ids.sort_unstable();
    for id in ids {
        let c = cases[id];
        let order = match (id, c.depth_first) {
            (0, _) => "control",
            (_, true) => "depth",
            _ => "breadth",
        };
        let words: usize = plans[c.plan()]
            .iter()
            .map(|r| r.low.len() + r.high.len())
            .sum();
        let pairs = &timings[id];
        let candidate = median(pairs.iter().map(|&(ns, _)| ns));
        let control = median(pairs.iter().map(|&(_, ns)| ns));
        let ratio = median(
            pairs
                .iter()
                .map(|&(ns, baseline)| baseline * 1_000_000 / ns),
        );
        print!(
            "{log_n}\t{id}\t{order}\t{}\t{}\t{}\t{}\t{}\t{}\t{words}\t{candidate}\t{control}\t{:.6}",
            c.block,
            c.radix,
            c.unroll,
            c.leaf,
            c.split,
            c.packed as u8,
            ratio as f64 / 1e6
        );
        for (ns, baseline) in pairs {
            print!("\t{ns}\t{baseline}");
        }
        println!();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staged_matches_direct_products() {
        // Compute each vanishing polynomial from its roots. This bypasses
        // the recurrence and the butterfly network.
        for shift in [F::ZERO, element(5), element(SHIFT)] {
            let data: Vec<_> = (0..16).map(|i| element(i * i + 13)).collect();
            let mut values = data.clone();
            kernels::staged(&mut values, &twiddles(4, shift, 0));
            for (j, value) in values.into_iter().enumerate() {
                let x = shift + element(j as u64);
                let mut expected = F::ZERO;
                for (k, &c) in data.iter().enumerate() {
                    let mut term = c;
                    for i in 0..4 {
                        if k & (1 << i) != 0 {
                            let s = |z| (0..1 << i).fold(F::ONE, |v, r| v * (z + element(r)));
                            term *= s(x) / s(element(1 << i));
                        }
                    }
                    expected += term;
                }
                assert_eq!(expected, value);
            }
        }
    }

    #[test]
    fn every_schedule_matches_staged() {
        let plans = all_plans(10, element(SHIFT));
        let mut seed = 7;
        let data: Vec<_> = (0..1024).map(|_| element(next(&mut seed))).collect();
        let mut expected = data.clone();
        kernels::staged(&mut expected, &plans[0]);
        for schedule in grid().into_iter().skip(1) {
            let mut actual = data.clone();
            kernels::run(&mut actual, &plans[schedule.plan()], schedule);
            assert!(actual == expected, "{schedule:?}");
        }
    }
}
