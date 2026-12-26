//! Interleave matched controls for the second round of M1 experiments.
use super::*;
use kyet_metal::DotKernel;

fn scan_sweep(gpu: &mut MetalContext, direction: Direction, n: usize) {
    let source = Inputs::new(42).table(2 << n, Inputs::word);
    let mut expected = vec![0; source.len()];
    direction.cpu(&source, &mut expected, false);
    let bytes = 8 * source.len();
    let mut variants = vec![String::from("cpu"), String::from("pooled")];
    variants.extend((0..18).map(|v| format!("v{v:02}")));
    for mode in ordered(variants) {
        gpu.clear();
        let id = format!("map/{direction:?}/n{n}/{mode}");
        if mode == "cpu" {
            bench(&id, 2 * bytes, &expected, || {
                let mut out = vec![0; source.len()];
                direction.cpu(black_box(&source), &mut out, false);
                (out, None)
            });
        } else {
            gpu.prepare_conversion(direction, false).unwrap();
            let variant = mode.strip_prefix('v').map(|s| s.parse::<usize>().unwrap());
            bench(&id, 4 * bytes + 2048, &expected, || {
                let out = match variant {
                    Some(v) => gpu.scan_variant(direction, black_box(&source), v),
                    None => gpu.scan128_control(direction, black_box(&source)),
                }
                .unwrap();
                (out, gpu.gpu_seconds())
            });
        }
    }
}

fn bit_sweep(gpu: &mut MetalContext, n: usize, b: usize) {
    let mut rng = Inputs::new(42);
    let words = rng.table(b << (n - 5), |g| g.word() as u32);
    let point = rng.table(n, quadratic128);
    let weights = gpu.prepare_factor(&point, 10).unwrap();
    let expected = weights.evaluate_packed_cpu(&words).unwrap();
    let p = words.len() * 4;
    let fixed = p + weights.bytes() + 16 * (n + b);
    let mut variants = vec![String::from("cpu"), String::from("packed")];
    variants.extend((0..8).map(|v| format!("v{v}")));
    for mode in ordered(variants) {
        gpu.clear();
        let id = format!("bits/n{n}/b{b}/{mode}");
        if mode == "cpu" {
            bench(&id, fixed, &expected, || {
                (
                    weights.evaluate_packed_cpu(black_box(&words)).unwrap(),
                    None,
                )
            });
        } else {
            let variant = mode.strip_prefix('v').map(|s| s.parse::<usize>().unwrap());
            let extra = if matches!(variant, Some(6 | 7)) {
                16384
            } else {
                0
            };
            bench(&id, fixed + p + p / 8 + extra, &expected, || {
                let out = match variant {
                    Some(v) => gpu.evaluate_bits_variant(black_box(&words), &weights, v),
                    None => gpu.evaluate_packed_prepared(black_box(&words), &weights),
                }
                .unwrap();
                (out, gpu.gpu_seconds())
            });
        }
    }
}

fn dot_sweep(gpu: &mut MetalContext, n: usize, b: usize) {
    let mut rng = Inputs::new(42);
    let tables: Vec<_> = (0..b)
        .map(|_| Table::from_evaluations(rng.table(1 << n, binary64)).unwrap())
        .collect();
    let point = rng.table(n, quadratic128);
    let expected = cpu(&tables, &point);
    let s = 8 * b << n;
    let fixed = s + 16 * (n + b);
    let mut variants = vec![
        (0, "cpu"),
        (8, "cpu-split"),
        (0, "drop"),
        (0, "release"),
        (0, "resident"),
    ];
    for k in if b == 2 {
        vec![6, 7, 8, 9]
    } else {
        vec![8, 10]
    } {
        for name in ["original", "grouped", "deferred", "split"] {
            variants.push((k, name))
        }
    }
    for (k, name) in ordered(variants) {
        gpu.clear();
        let id = format!(
            "dot/n{n}/b{b}/{}",
            if k == 0 {
                name.to_string()
            } else {
                format!("{name}-k{k}")
            }
        );
        match name {
            "cpu" => bench(&id, fixed + s / b, &expected, || {
                (cpu(black_box(&tables), black_box(&point)), None)
            }),
            "cpu-split" => bench(
                &id,
                fixed + 16 * ((1 << k) + (1 << (n - k))),
                &expected,
                || (factor_cpu(black_box(&tables), black_box(&point), k), None),
            ),
            "resident" => {
                let batch = gpu.pack(&tables).unwrap();
                bench(&id, fixed + s * 5 / 2, &expected, || {
                    (
                        gpu.trial(&batch, &point, Default::default()).unwrap(),
                        gpu.gpu_seconds(),
                    )
                });
            }
            _ => {
                let peak = fixed
                    + s
                    + if k == 0 {
                        3 * s / 2
                    } else {
                        16 * ((1 << k) + ((b + 1) << (n - k)))
                    };
                bench(&id, peak, &expected, || {
                    let batch = gpu.pack(black_box(&tables)).unwrap();
                    let p = black_box(&point);
                    let result = if k == 0 {
                        gpu.trial(&batch, p, Default::default()).unwrap()
                    } else {
                        let factor = gpu.prepare_factor(p, k).unwrap();
                        match name {
                            "original" => gpu.evaluate_factor_prepared(&batch, &factor),
                            "grouped" => gpu.evaluate_dot(&batch, &factor, DotKernel::Grouped),
                            "deferred" => gpu.evaluate_dot(&batch, &factor, DotKernel::Deferred),
                            "split" => gpu.evaluate_dot(&batch, &factor, DotKernel::Split),
                            _ => unreachable!(),
                        }
                        .unwrap()
                    };
                    if name == "drop" {
                        drop(batch)
                    } else {
                        gpu.release(batch).unwrap()
                    }
                    (result, gpu.gpu_seconds())
                });
            }
        }
    }
}

pub(super) fn run(gpu: &mut MetalContext) {
    for (n, b) in ordered([(16, 2), (16, 32), (20, 4)]) {
        if smoke() && b != 2 {
            continue;
        }
        dot_sweep(gpu, n, b);
    }
    for n in ordered([18, 20]) {
        if smoke() && n != 18 {
            continue;
        }
        for direction in ordered([Direction::QuadraticToBinary, Direction::BinaryToQuadratic]) {
            scan_sweep(gpu, direction, n)
        }
    }
    for (n, b) in ordered([(16, 2), (18, 64), (20, 64), (20, 128)]) {
        if smoke() && b != 2 {
            continue;
        }
        bit_sweep(gpu, n, b);
    }
}
