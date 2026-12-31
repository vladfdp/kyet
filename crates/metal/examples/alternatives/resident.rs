//! Four evaluation points over the same packed Boolean tables.
use super::steady::sustained;
use super::*;
use kyet_metal::evaluate_packed_cpu;
use std::thread;

const N: usize = 20;
const BATCH: usize = 128;
const COUNT: usize = 4;
const ARMS: [&str; 8] = [
    "cpu",
    "workers4",
    "copy-each",
    "copy-once",
    "separate",
    "resident",
    "cpu-prepared",
    "resident-prepared",
];

// Even Williams square. Across eight rotations every treatment occupies
// every position once and every ordered pair is adjacent once.
fn treatments() -> [&'static str; 8] {
    let rotations: Vec<_> = std::env::args()
        .filter_map(|s| {
            s.strip_prefix("--rotation=")
                .map(|r| r.parse::<usize>().unwrap())
        })
        .collect();
    assert!(rotations.len() <= 1);
    let r = rotations.first().copied().unwrap_or_default();
    assert!(r < ARMS.len());
    let arms = [0, 1, 7, 2, 6, 3, 5, 4].map(|i| ARMS[(i + r) % ARMS.len()]);
    eprintln!("resident\trotation={r}\torder={}", arms.join(","));
    arms
}

fn workers(words: &[u32], points: &[Vec<Quadratic128>]) -> Vec<Vec<Quadratic128>> {
    thread::scope(|scope| {
        let handles: Vec<_> = points
            .iter()
            .map(|point| scope.spawn(move || evaluate_packed_cpu(words, point, true).unwrap()))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

/// Times four known points with separate or shared packing and synchronization.
pub(super) fn run(gpu: &mut MetalContext) {
    let mut rng = Inputs::new(309);
    let words = rng.table(BATCH << (N - 5), |g| g.word() as u32);
    let points: Vec<_> = (0..COUNT).map(|_| rng.table(N, quadratic128)).collect();
    let expected: Vec<_> = points
        .iter()
        .map(|r| evaluate_packed_cpu(&words, r, false).unwrap())
        .collect();

    let p = words.len() * 4;
    let fixed = p + COUNT * 16 * (N + BATCH);
    let weights = 16 * (1024 + (1 << (N - 10)));
    let dots = p / 8;
    for arm in treatments() {
        gpu.clear();
        let resident = matches!(arm, "separate" | "resident" | "resident-prepared")
            .then(|| gpu.pack_bits(&words, N).unwrap());
        let build = |ctx: &MetalContext| {
            points
                .iter()
                .map(|r| ctx.prepare_factor(black_box(r), 10).unwrap())
                .collect::<Vec<_>>()
        };
        let prepared = arm.ends_with("-prepared").then(|| build(gpu));
        let extra = match arm {
            "cpu" => weights + 96,
            "workers4" => COUNT * (weights + 96),
            "cpu-prepared" => COUNT * weights + 96,
            "copy-each" => p + weights + dots,
            "separate" => p + COUNT * weights + dots,
            "copy-once" | "resident" | "resident-prepared" => p + COUNT * (weights + dots),
            _ => unreachable!(),
        };
        let id = format!("resident/n{N}/b{BATCH}/p{COUNT}/{arm}");
        sustained(&id, fixed + extra, &expected, || {
            let input = black_box(words.as_slice());
            let targets = black_box(points.as_slice());
            match arm {
                "cpu" => (
                    targets
                        .iter()
                        .map(|r| evaluate_packed_cpu(input, r, true).unwrap())
                        .collect(),
                    None,
                ),
                "workers4" => (workers(input, targets), None),
                "cpu-prepared" => (
                    prepared
                        .as_ref()
                        .unwrap()
                        .iter()
                        .map(|f| f.evaluate_panels_cpu(input).unwrap())
                        .collect(),
                    None,
                ),
                "copy-each" | "separate" => {
                    let factors = (arm == "separate").then(|| build(gpu));
                    let mut interval = Some(0.0);
                    let values = targets
                        .iter()
                        .enumerate()
                        .map(|(i, r)| {
                            let result = if let Some(ref f) = factors {
                                gpu.evaluate_bits_resident(
                                    black_box(resident.as_ref().unwrap()),
                                    &f[i],
                                )
                            } else {
                                gpu.evaluate_packed(input, r)
                            }
                            .unwrap();
                            interval = interval.zip(gpu.gpu_seconds()).map(|(a, b)| a + b);
                            result
                        })
                        .collect();
                    (values, interval)
                }
                "copy-once" | "resident" | "resident-prepared" => {
                    let copy = (arm == "copy-once").then(|| gpu.pack_bits(input, N).unwrap());
                    let batch = black_box(copy.as_ref().or(resident.as_ref()).unwrap());
                    let fresh = prepared.is_none().then(|| build(gpu));
                    let factors = fresh.as_ref().or(prepared.as_ref()).unwrap();
                    let values = gpu.evaluate_bits_many(batch, black_box(factors)).unwrap();
                    if let Some(b) = copy {
                        gpu.release_bits(b).unwrap();
                    }
                    (values, gpu.gpu_seconds())
                }
                _ => unreachable!(),
            }
        });
        // The pool holds four allocations. Returning the input after the
        // four dot buffers evicts one of them in the copy-once arm.
        let retained = match arm {
            "copy-each" => p + dots,
            "copy-once" => p + (COUNT - 1) * dots,
            "resident" | "resident-prepared" => COUNT * dots,
            "separate" => dots,
            _ => 0,
        };
        assert_eq!(gpu.retained_bytes(), retained);
    }
    gpu.clear();
}
