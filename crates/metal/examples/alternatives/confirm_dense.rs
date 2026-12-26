//! Confirm the borrowed default and the pack-and-release wrapper on a new seed.
use super::*;

fn confirm(gpu: &mut MetalContext, n: usize, b: usize) {
    let mut rng = Inputs::new(309);
    let tables: Vec<_> = (0..b)
        .map(|_| Table::from_evaluations(rng.table(1 << n, binary64)).unwrap())
        .collect();
    let point = rng.table(n, quadratic128);
    let expected = cpu(&tables, &point);

    // Keep the Rust input, point and returned scalars in every payload.
    // GPU cases also have a packed copy, even when packed before timing.
    let s = 8 * b << n;
    let fixed = s + 16 * (n + b);
    let dense = fixed + s + 3 * s / 2;
    let split = n == 16 && (1..=4).contains(&b);
    let default = if split {
        // Low weights, high weights and one high-length dot vector per table.
        fixed + s + 16 * (512 + (b + 1) * 128)
    } else {
        dense
    };

    // Place matched lifetimes next to each other in both process orders.
    for name in ordered([
        "cpu",
        "cpu-split-k8",
        "trial-drop",
        "default-drop",
        "trial-release",
        "tables",
        "trial-resident",
        "default-resident",
    ]) {
        if !split && matches!(name, "default-drop" | "default-resident") {
            continue;
        }
        gpu.clear();
        let id = format!("densecheck/n{n}/b{b}/{name}");
        match name {
            "cpu" => bench(&id, fixed + s / b, &expected, || {
                (cpu(black_box(&tables), black_box(&point)), None)
            }),
            "cpu-split-k8" => {
                let weights = 16 * (256 + (1 << (n - 8)));
                bench(&id, fixed + weights, &expected, || {
                    (factor_cpu(black_box(&tables), black_box(&point), 8), None)
                });
            }
            "tables" => bench(&id, default, &expected, || {
                let result = gpu
                    .evaluate_tables(black_box(&tables), black_box(&point))
                    .unwrap();
                (result, gpu.gpu_seconds())
            }),
            "trial-drop" | "trial-release" | "default-drop" => {
                let trial = name != "default-drop";
                let release = name == "trial-release";
                let peak = if trial { dense } else { default };
                bench(&id, peak, &expected, || {
                    let batch = gpu.pack(black_box(&tables)).unwrap();
                    let p = black_box(&point);
                    let result = if trial {
                        gpu.trial(&batch, p, Default::default())
                    } else {
                        gpu.evaluate_ext(&batch, p)
                    }
                    .unwrap();
                    if release {
                        gpu.release(batch).unwrap();
                    } else {
                        drop(batch);
                    }
                    (result, gpu.gpu_seconds())
                });
            }
            "trial-resident" | "default-resident" => {
                let trial = name == "trial-resident";
                let peak = if trial { dense } else { default };
                let input = gpu.pack(&tables).unwrap();
                bench(&id, peak, &expected, || {
                    let batch = black_box(&input);
                    let p = black_box(&point);
                    let result = if trial {
                        gpu.trial(batch, p, Default::default())
                    } else {
                        gpu.evaluate_ext(batch, p)
                    }
                    .unwrap();
                    (result, gpu.gpu_seconds())
                });
            }
            _ => unreachable!(),
        }
    }
}

pub(super) fn run(gpu: &mut MetalContext) {
    for (n, b) in ordered([(16, 1), (16, 2), (16, 3), (16, 4), (16, 32), (20, 4)]) {
        if smoke() && b != 2 {
            continue;
        }
        confirm(gpu, n, b);
    }
}
