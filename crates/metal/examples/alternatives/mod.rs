use super::common::{Inputs, binary64, quadratic128};
use kyet_field::{Binary64, ExtensionField, Field, Quadratic128};
use kyet_metal::{Direction, MetalContext, additive::AdditivePlan, one_product, product_messages};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Table, MultilinearPoly};
use std::{fmt::Debug, hint::black_box, time::Instant};

mod blocked;
mod boolean;
mod confirm;
mod confirm_dense;
mod interleave;
mod resident;
mod steady;
mod transforms;
mod tune;

fn smoke() -> bool {
    std::env::args().any(|a| a == "--test")
}

fn ordered<T>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut v: Vec<_> = items.into_iter().collect();
    if std::env::args().any(|a| a == "--reverse") {
        v.reverse()
    }
    v
}

// Verify every returned element outside the sample, including the two warm-ups.
fn bench<T: PartialEq + Debug>(
    id: &str,
    peak: usize,
    expected: &T,
    mut work: impl FnMut() -> (T, Option<f64>),
) {
    let dry = smoke();
    let mut rows = Vec::new();
    for i in 0..if dry { 2 } else { 11 } {
        let start = Instant::now();
        let (actual, interval) = black_box(work());
        let ns = start.elapsed().as_nanos();
        assert_eq!(&actual, expected, "{id}");
        if !dry && i > 0 {
            rows.push((
                i - 1,
                ns,
                (interval.unwrap_or_default() * 1e9).round() as u64,
            ));
        }
    }
    for (sample, ns, device) in rows {
        println!("{id}\t{ns}\t{device}\t{peak}\t{sample}");
    }
}

fn cpu(tables: &[Table<Binary64>], point: &[Quadratic128]) -> Vec<Quadratic128> {
    tables
        .iter()
        .map(|t| t.evaluate_ext(point).unwrap())
        .collect()
}

// The same two short weight vectors as the GPU. Use a scalar PMULL dot product for each row.
fn factor_cpu(tables: &[Table<Binary64>], point: &[Quadratic128], k: usize) -> Vec<Quadratic128> {
    let low = one_product(&point[..k]);
    let high = one_product(&point[k..]);
    tables
        .iter()
        .map(|t| {
            t.evaluations().chunks_exact(low.len()).zip(&high).fold(
                Quadratic128::ZERO,
                |acc, (row, &weight)| {
                    let dot = row
                        .iter()
                        .zip(&low)
                        .fold(Quadratic128::ZERO, |sum, (&x, &w)| sum + w.mul_base(x));
                    acc + dot * weight
                },
            )
        })
        .collect()
}

fn dense(gpu: &mut MetalContext, n: usize, b: usize) {
    let mut rng = Inputs::new(42);
    let tables: Vec<_> = (0..b)
        .map(|_| Table::from_evaluations(rng.table(1 << n, binary64)).unwrap())
        .collect();
    let point = rng.table(n, quadratic128);
    let expected = cpu(&tables, &point);
    let s = (b * 8) << n;
    let fixed = s + 16 * (n + b);
    let prefix = format!("dense/n{n}/b{b}");
    let mut cases = vec![
        ("cpu", 0),
        ("drop", 0),
        ("release", 0),
        ("resident", 0),
        ("owned", 0),
        ("cpu-factor", 8),
    ];
    for k in if b == 2 {
        vec![5, 6, 7, 8, 9, 10]
    } else {
        vec![6, 8, 10]
    } {
        cases.extend([("split", k), ("prepared", k)]);
    }
    for k in if b == 2 {
        vec![1, 2, 3, 4, 5, 6]
    } else {
        vec![1, 3, 6]
    } {
        cases.push(("tile", k));
        if k == 1 || k == 6 {
            cases.push(("tile-control", k));
        }
    }
    for (name, k) in ordered(cases) {
        gpu.clear();
        let id = format!("{prefix}/{name}/k{k}");
        let dots = 16 * b << (n - k);
        let weights = 16 * ((1 << k) + (1 << (n - k)));
        match name {
            "cpu" => bench(&id, fixed + s / b, &expected, || {
                (cpu(black_box(&tables), black_box(&point)), None)
            }),
            "cpu-factor" => bench(&id, fixed + weights, &expected, || {
                (factor_cpu(black_box(&tables), black_box(&point), k), None)
            }),
            "resident" | "prepared" => {
                let input = gpu.pack(&tables).unwrap();
                let factor = (name == "prepared").then(|| gpu.prepare_factor(&point, k).unwrap());
                let peak = fixed
                    + s
                    + if factor.is_some() {
                        weights + dots
                    } else {
                        3 * s / 2
                    };
                bench(&id, peak, &expected, || {
                    let result = if let Some(f) = &factor {
                        gpu.evaluate_factor_prepared(&input, f)
                    } else {
                        gpu.trial(&input, &point, Default::default())
                    }
                    .unwrap();
                    (result, gpu.gpu_seconds())
                });
            }
            _ => {
                let extra = match name {
                    "owned" => s / 2,
                    "split" => dots + weights,
                    "tile" | "tile-control" => dots,
                    _ => 3 * s / 2,
                };
                bench(&id, fixed + s + extra, &expected, || {
                    let batch = gpu.pack(black_box(&tables)).unwrap();
                    let p = black_box(&point);
                    let result = if name == "owned" {
                        gpu.evaluate_ext_owned(batch, p).unwrap()
                    } else {
                        let result = match name {
                            "tile" => gpu.evaluate_tiles(&batch, p, k),
                            "tile-control" => gpu.evaluate_tiles_control(&batch, p, k),
                            "split" => gpu.evaluate_factor(&batch, p, k),
                            _ => gpu.trial(&batch, p, Default::default()),
                        }
                        .unwrap();
                        if name == "drop" {
                            drop(batch)
                        } else {
                            gpu.release(batch).unwrap()
                        }
                        result
                    };
                    (result, gpu.gpu_seconds())
                });
            }
        }
    }
}

pub(super) fn run() {
    let mut gpu = MetalContext::new().unwrap();
    eprintln!("MSL 3.0 {:?}", gpu.device_info());
    println!("case\twall_ns\tgpu_ns\tpeak_bytes\tsample");
    if std::env::args().any(|a| a == "--resident") {
        return resident::run(&mut gpu);
    }
    if std::env::args().any(|a| a == "--blocked") {
        return blocked::run(&mut gpu);
    }
    if std::env::args().any(|a| a == "--steady") {
        return steady::run(&mut gpu);
    }
    if std::env::args().any(|a| a == "--interleave") {
        return interleave::run(&mut gpu);
    }
    if std::env::args().any(|a| a == "--rounds") {
        return transforms::rounds(&mut gpu);
    }
    if std::env::args().any(|a| a == "--confirm") {
        confirm_dense::run(&mut gpu);
        return confirm::run(&mut gpu);
    }
    if std::env::args().any(|a| a == "--tune") {
        return tune::run(&mut gpu);
    }
    for (n, b) in ordered([(16, 2), (16, 32), (20, 4)]) {
        if smoke() && b != 2 {
            continue;
        }
        dense(&mut gpu, n, b);
    }
    transforms::run(&mut gpu);
    boolean::run(&mut gpu);
}
