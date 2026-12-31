use super::*;

// Compare bit layouts on exactly the same Boolean evaluations and point.
// A panel consists of 32 tables with their entries at a common index in one word.
fn pack(tables: &[Table<Binary64>]) -> Vec<u32> {
    tables
        .iter()
        .flat_map(|t| {
            t.evaluations().chunks_exact(32).map(|row| {
                row.iter()
                    .enumerate()
                    .fold(0, |bits, (i, x)| bits | ((x.to_bits() as u32) << i))
            })
        })
        .collect()
}

fn run_shape(gpu: &mut MetalContext, n: usize, b: usize) {
    let count = 1usize << n;
    let mut rng = Inputs::new(42);
    let sliced: Vec<_> = (0..count * b.div_ceil(32))
        .map(|_| rng.word() as u32)
        .collect();
    let point = rng.table(n, quadratic128);
    let tables: Vec<_> = (0..b)
        .map(|t| {
            let values = (0..count)
                .map(|i| {
                    let bit = (sliced[t / 32 * count + i] >> (t % 32)) & 1;
                    Binary64::from_bits(u64::from(bit)).unwrap()
                })
                .collect();
            Table::from_evaluations(values).unwrap()
        })
        .collect();
    let expected = cpu(&tables, &point);
    let packed = pack(&tables);
    let p = packed.len() * 4;
    let weights = 16 * (1024 + (1 << (n - 10)));
    let fixed = 16 * (n + b);
    let mut paths = vec!["dense", "pack-call", "packed-cpu", "packed", "packed-fresh"];
    if b % 32 == 0 {
        paths.extend(["sliced-cpu", "sliced", "sliced-fresh"]);
    }
    for path in ordered(paths) {
        gpu.clear();
        let id = format!("boolean/n{n}/b{b}/{path}");
        let prepared = matches!(path, "packed" | "sliced" | "packed-cpu" | "sliced-cpu")
            .then(|| gpu.prepare_factor(&point, 10).unwrap());
        let peak = fixed
            + match path {
                "dense" => 64 * p + 64 * p / b,
                "pack-call" => 64 * p + 2 * p + p / 8 + weights,
                "packed-cpu" => p + weights,
                "sliced-cpu" => p + weights + 512,
                _ => 2 * p + p / 8 + weights,
            };
        bench(&id, peak, &expected, || {
            let out = match path {
                "dense" => return (cpu(black_box(&tables), black_box(&point)), None),
                "pack-call" => {
                    let input = pack(black_box(&tables));
                    let factor = gpu.prepare_factor(&point, 10).unwrap();
                    gpu.evaluate_packed_wide(&input, &factor)
                }
                "packed-cpu" => {
                    return (
                        prepared
                            .as_ref()
                            .unwrap()
                            .evaluate_packed_cpu(black_box(&packed))
                            .unwrap(),
                        None,
                    );
                }
                "sliced-cpu" => {
                    return (
                        prepared
                            .as_ref()
                            .unwrap()
                            .evaluate_sliced_cpu(black_box(&sliced))
                            .unwrap(),
                        None,
                    );
                }
                "packed" => {
                    gpu.evaluate_packed_wide(black_box(&packed), prepared.as_ref().unwrap())
                }
                "sliced" => {
                    gpu.evaluate_sliced_prepared(black_box(&sliced), prepared.as_ref().unwrap())
                }
                "packed-fresh" => {
                    let factor = gpu.prepare_factor(&point, 10).unwrap();
                    gpu.evaluate_packed_wide(black_box(&packed), &factor)
                }
                "sliced-fresh" => gpu.evaluate_sliced(black_box(&sliced), &point),
                _ => unreachable!(),
            }
            .unwrap();
            (out, gpu.gpu_seconds())
        });
    }
}
pub(super) fn run(gpu: &mut MetalContext) {
    for (n, b) in ordered([(16, 2), (16, 32), (16, 64), (18, 32), (18, 64)]) {
        if smoke() && (n, b) != (16, 32) {
            continue;
        }
        run_shape(gpu, n, b);
    }
}
