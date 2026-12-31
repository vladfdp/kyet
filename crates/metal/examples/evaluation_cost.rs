//! Separate evaluation, input packing, buffer recycling and command costs.
//! Hold the original ordered schedule fixed as the ordinary evaluator evolves.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[allow(dead_code)]
#[path = "../../../benches/common/mod.rs"]
mod common;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn main() {
    use common::{Inputs, binary64, quadratic128};
    use kyet_metal::MetalContext;
    use kyet_polynomial::{MultilinearEvaluationPolynomial as Table, MultilinearPoly};
    use std::{hint::black_box, time::Instant};

    let mut inputs = Inputs::new(42);
    let tables: Vec<_> = (0..2)
        .map(|_| Table::from_evaluations(inputs.table(1 << 16, binary64)).unwrap())
        .collect();
    let point = inputs.table(16, quadratic128);
    let expected: Vec<_> = tables
        .iter()
        .map(|t| t.evaluate_ext(&point).unwrap())
        .collect();
    let tiny = [Table::from_evaluations(inputs.table(2, binary64)).unwrap()];
    let scalar = [tiny[0].evaluate_ext(&point[..1]).unwrap()];
    let mut gpu = MetalContext::new().unwrap();
    let smoke = std::env::args().any(|a| a == "--test");
    let reverse = std::env::args().any(|a| a == "--reverse");
    let mut arms = [
        "cpu",
        "drop",
        "zero-drop",
        "release",
        "zero-release",
        "owned",
        "resident",
        "one-pair",
    ];
    if reverse {
        arms.reverse()
    }
    println!("block\tarm\tcall\twall_ns\tpack_ns\teval_ns\tgpu_ns\tpool_bytes");
    for block in 0..if smoke { 1 } else { 16 } {
        // Rotate the preceding arm and distribute each arm over all time slots.
        for &arm in &arms {
            gpu.clear();
            let resident = match arm {
                "resident" => Some(gpu.pack(&tables).unwrap()),
                "one-pair" => Some(gpu.pack(&tiny).unwrap()),
                _ => None,
            };
            let mut rows = Vec::with_capacity(20);
            for call in 0..if smoke { 2 } else { 20 } {
                let start = Instant::now();
                let mut pack = 0;
                let mut eval = 0;
                let out = if arm == "cpu" {
                    black_box(&tables)
                        .iter()
                        .map(|t| t.evaluate_ext(black_box(&point)).unwrap())
                        .collect::<Vec<_>>()
                } else {
                    let batch = if arm.starts_with("zero") {
                        Some(
                            gpu.populate(2, 1 << 16, |i, dst| {
                                for (slot, &x) in
                                    dst.iter_mut().zip(black_box(&tables)[i].evaluations())
                                {
                                    *slot = x.to_bits();
                                }
                            })
                            .unwrap(),
                        )
                    } else if resident.is_none() {
                        Some(gpu.pack(black_box(&tables)).unwrap())
                    } else {
                        None
                    };
                    let middle = Instant::now();
                    let value = if arm == "owned" {
                        gpu.evaluate_ext_owned(batch.unwrap(), black_box(&point))
                            .unwrap()
                    } else {
                        let input = resident.as_ref().or(batch.as_ref()).unwrap();
                        let p = if arm == "one-pair" {
                            &point[..1]
                        } else {
                            &point
                        };
                        let value = gpu
                            .trial(black_box(input), black_box(p), Default::default())
                            .unwrap();
                        eval = middle.elapsed().as_nanos();
                        if let Some(b) = batch {
                            if arm.ends_with("release") {
                                gpu.release(b).unwrap()
                            } else {
                                drop(b)
                            }
                        }
                        value
                    };
                    if arm == "owned" {
                        eval = middle.elapsed().as_nanos()
                    }
                    if resident.is_none() {
                        pack = middle.duration_since(start).as_nanos()
                    }
                    value
                };
                let wall = start.elapsed().as_nanos();
                let interval = if arm == "cpu" {
                    0
                } else {
                    (gpu.gpu_seconds().unwrap_or_default() * 1e9).round() as u64
                };
                let pool = gpu.retained_bytes();
                let expected_pool = match arm {
                    "cpu" => 0,
                    "release" | "zero-release" => 5 << 19,
                    "one-pair" => 16,
                    _ => 3 << 19,
                };
                assert_eq!(pool, expected_pool, "{arm}");
                let oracle = if arm == "one-pair" {
                    &scalar[..]
                } else {
                    &expected
                };
                assert_eq!(out, oracle, "{arm}");
                rows.push((call, wall, pack, eval, interval, pool));
            }
            if !smoke {
                for (call, wall, pack, eval, interval, pool) in rows {
                    println!("{block}\t{arm}\t{call}\t{wall}\t{pack}\t{eval}\t{interval}\t{pool}");
                }
            }
        }
        arms.rotate_left(1);
    }
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn main() {
    eprintln!("This example requires Apple Silicon macOS.");
}
