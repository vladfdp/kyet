use super::*;

fn transforms(gpu: &mut MetalContext, n: usize) {
    let v = Inputs::new(42).table(1 << n, binary64);
    let s = v.len() * 8;
    let w = s - 8;
    let expected = AdditivePlan::new(n).unwrap().transform(&v).unwrap();
    for variant in ordered(["cpu-plan", "cpu", "gpu", "cpu-fresh", "gpu-fresh", "upload"]) {
        gpu.clear();
        let id = format!("additive/n{n}/{variant}");
        match variant {
            "cpu-plan" => bench(&id, w, &(), || {
                black_box(AdditivePlan::new(n).unwrap());
                ((), None)
            }),
            "cpu" => {
                let plan = AdditivePlan::new(n).unwrap();
                bench(&id, 2 * s + w, &expected, || {
                    (plan.transform(black_box(&v)).unwrap(), None)
                });
            }
            "gpu" => {
                let prepared = gpu
                    .prepare_additive(&AdditivePlan::new(n).unwrap())
                    .unwrap();
                bench(&id, 3 * s + w, &expected, || {
                    (
                        gpu.additive_fft(&prepared, black_box(&v)).unwrap(),
                        gpu.gpu_seconds(),
                    )
                });
            }
            "cpu-fresh" => bench(&id, 2 * s + w, &expected, || {
                (
                    AdditivePlan::new(n)
                        .unwrap()
                        .transform(black_box(&v))
                        .unwrap(),
                    None,
                )
            }),
            "gpu-fresh" => bench(&id, 3 * s + 2 * w, &expected, || {
                let plan = AdditivePlan::new(n).unwrap();
                let prepared = gpu.prepare_additive(&plan).unwrap();
                (
                    gpu.additive_fft(&prepared, black_box(&v)).unwrap(),
                    gpu.gpu_seconds(),
                )
            }),
            "upload" => {
                let plan = AdditivePlan::new(n).unwrap();
                bench(&id, 2 * w, &(), || {
                    black_box(gpu.prepare_additive(&plan).unwrap());
                    ((), None)
                });
            }
            _ => unreachable!(),
        }
    }
}

fn round(gpu: &mut MetalContext, n: usize, b: usize) {
    let mut rng = Inputs::new(42);
    let t: Vec<_> = (0..b)
        .map(|_| Table::from_evaluations(rng.table(1 << n, binary64)).unwrap())
        .collect();
    let r = quadratic128(&mut rng);
    let expected = product_messages(&t).unwrap();
    let folded: Vec<_> = t.iter().map(|x| x.fold_ext(r).unwrap()).collect();
    let s = 8 * b << n;
    let out = 12 * b;
    let partials = out * ((1usize << (n - 1)).div_ceil(256));
    for variant in ordered(["message", "resident", "cpu", "gpu"]) {
        gpu.clear();
        let id = format!("round/n{n}/b{b}/{variant}");
        match variant {
            "message" => bench(&id, s + out, &expected, || {
                (product_messages(black_box(&t)).unwrap(), None)
            }),
            "resident" => {
                let batch = gpu.pack(&t).unwrap();
                bench(&id, 2 * s + out + partials, &expected, || {
                    (gpu.product_messages(&batch).unwrap(), gpu.gpu_seconds())
                });
            }
            "cpu" => bench(
                &id,
                2 * s + out + 16,
                &(expected.clone(), folded.clone()),
                || {
                    let message = product_messages(black_box(&t)).unwrap();
                    black_box(&message);
                    let challenge = black_box(r);
                    let result = t.iter().map(|x| x.fold_ext(challenge).unwrap()).collect();
                    ((message, result), None)
                },
            ),
            "gpu" => bench(
                &id,
                3 * s + out + partials + 16,
                &(expected.clone(), folded.clone()),
                || {
                    let batch = gpu.pack(black_box(&t)).unwrap();
                    let message = gpu.product_messages(&batch).unwrap();
                    let first = gpu.gpu_seconds();
                    black_box(&message);
                    let bound = gpu.fold_ext_owned(batch, black_box(r)).unwrap().unwrap();
                    let result = gpu.read(&bound).unwrap();
                    gpu.release(bound).unwrap();
                    (
                        (message, result),
                        first.zip(gpu.gpu_seconds()).map(|(a, b)| a + b),
                    )
                },
            ),
            _ => unreachable!(),
        }
    }
}

fn scan(gpu: &mut MetalContext, n: usize, d: Direction) {
    let input = Inputs::new(42).table(2 << n, Inputs::word);
    let s = input.len() * 8;
    let mut expected = vec![0; input.len()];
    d.cpu(&input, &mut expected, false);
    for variant in ordered(["cpu", "fresh", "pooled", "unrolled"]) {
        gpu.clear();
        let id = format!("scan/{d:?}/n{n}/{variant}");
        if variant == "cpu" {
            bench(&id, 2 * s, &expected, || {
                let mut out = vec![0; input.len()];
                d.cpu(black_box(&input), &mut out, false);
                (out, None)
            });
        } else {
            gpu.prepare_conversion(d, false).unwrap();
            bench(&id, 4 * s + 2048, &expected, || {
                let x = black_box(&input);
                let result = match variant {
                    "fresh" => gpu.convert_fresh(d, x, false),
                    "pooled" => gpu.scan128_control(d, x),
                    _ => gpu.scan128(d, x),
                }
                .unwrap();
                (result, gpu.gpu_seconds())
            });
        }
    }
}

pub(super) fn run(gpu: &mut MetalContext) {
    for n in ordered([16, 20]) {
        if smoke() && n != 16 {
            continue;
        }
        transforms(gpu, n);
        round(gpu, n, 2);
        for d in ordered([Direction::QuadraticToBinary, Direction::BinaryToQuadratic]) {
            scan(gpu, n, d);
        }
    }
}

// Compare message formation alone. Packing and the subsequent challenge
// fold are outside this sweep. The original round() times the full boundary.
pub(super) fn rounds(gpu: &mut MetalContext) {
    for (n, b) in ordered([(16, 2), (20, 2), (16, 32)]) {
        let mut rng = Inputs::new(42);
        let tables: Vec<_> = (0..b)
            .map(|_| Table::from_evaluations(rng.table(1 << n, binary64)).unwrap())
            .collect();
        let expected = product_messages(&tables).unwrap();
        let s = 8 * b << n;
        let out = 24 * (b / 2);
        for (name, groups) in ordered([("cpu", 0), ("simd1", 1), ("simd4", 4), ("simd8", 8)]) {
            gpu.clear();
            let id = format!("reduce/n{n}/b{b}/{name}");
            if groups == 0 {
                assert_eq!(product_messages(black_box(&tables)).unwrap(), expected);
                bench(&id, s + out, &expected, || {
                    (product_messages(black_box(&tables)).unwrap(), None)
                });
                continue;
            }

            // Only the partial buffer returns to the cleared pool. Measure
            // its actual capacity so the report uses the pipeline's SIMD width.
            let batch = gpu.pack(&tables).unwrap();
            assert_eq!(
                gpu.product_messages_grouped(&batch, groups).unwrap(),
                expected
            );
            let partials = gpu.retained_bytes();
            bench(
                &id,
                s + batch.capacity_bytes() + out + partials,
                &expected,
                || {
                    let message = if groups == 1 {
                        gpu.product_messages(black_box(&batch))
                    } else {
                        gpu.product_messages_grouped(black_box(&batch), groups)
                    }
                    .unwrap();
                    (message, gpu.gpu_seconds())
                },
            );
            assert_eq!(gpu.retained_bytes(), partials);
        }
    }
    gpu.clear();
}
