//! Sustained native packed calls on the confirmation fixtures.
use super::*;
use kyet_metal::evaluate_packed_cpu;
use std::{thread, time::Duration};

const N: usize = 20;
const WORKERS: usize = 4;
const WARMUP: Duration = Duration::from_millis(200);
const SAMPLES: usize = 15;

// Include creation, joining, four independent host factor builds and merging
// in the call. Each worker borrows a contiguous slice of whole input tables.
fn four_workers(words: &[u32], point: &[Quadratic128]) -> Vec<Quadratic128> {
    let table_words = 1usize << (N - 5);
    assert_eq!(words.len() % (WORKERS * table_words), 0);
    let stride = words.len() / WORKERS;
    let mut output = Vec::with_capacity(words.len() / table_words);
    thread::scope(|scope| {
        let handles: [_; WORKERS] = std::array::from_fn(|i| {
            let input = &words[i * stride..(i + 1) * stride];
            scope.spawn(move || evaluate_packed_cpu(input, point, true).unwrap())
        });
        // Joining in input order preserves table order regardless of completion.
        for handle in handles {
            output.extend_from_slice(&handle.join().unwrap());
        }
    });
    output
}

/// Times consecutive checked calls after a shared warm-up budget.
///
/// Sample zero is the first call after preflight. It counts toward the
/// budget, and the ordinary TSV summarizer omits it from medians.
pub(super) fn sustained(
    id: &str,
    peak: usize,
    expected: &[Quadratic128],
    mut work: impl FnMut() -> (Vec<Quadratic128>, Option<f64>),
) {
    assert_eq!(black_box(work()).0.as_slice(), expected, "{id} preflight");
    if smoke() {
        assert_eq!(black_box(work()).0.as_slice(), expected, "{id} reuse");
        return;
    }
    let mut checked_call = || {
        let start = Instant::now();
        let (actual, interval) = black_box(work());
        let elapsed = start.elapsed();
        assert_eq!(actual.as_slice(), expected, "{id}");
        let gpu_ns = (interval.unwrap_or_default() * 1e9).round() as u64;
        (elapsed, gpu_ns)
    };
    let mut rows = [(Duration::ZERO, 0u64); SAMPLES + 1];
    let begin = Instant::now();
    let mut measured = Duration::ZERO;
    let mut calls = 0usize;
    while measured < WARMUP {
        let sample = checked_call();
        if calls == 0 {
            rows[0] = sample;
        }
        calls += 1;
        measured += sample.0;
    }
    let elapsed = begin.elapsed();
    for row in &mut rows[1..] {
        *row = checked_call();
    }

    // Defer both streams until all calls, including the first steady one,
    // have finished. Elapsed warm-up time includes validation and drops.
    eprintln!(
        "warmup\t{id}\tcalls={calls}\tmeasured_ns={}\telapsed_ns={}",
        measured.as_nanos(),
        elapsed.as_nanos(),
    );
    for (sample, (wall, device)) in rows.into_iter().enumerate() {
        println!("{id}\t{}\t{device}\t{peak}\t{sample}", wall.as_nanos());
    }
}

/// Compares fresh and prepared packed evaluations at two large batch sizes.
pub(super) fn run(gpu: &mut MetalContext) {
    for batch in ordered([64usize, 128]) {
        let mut rng = Inputs::new(309);
        let words = rng.table(batch << (N - 5), |g| g.word() as u32);
        let point = rng.table(N, quadratic128);
        let expected = evaluate_packed_cpu(&words, &point, false).unwrap();
        let p = 4 * words.len();
        let weights = 16 * (1024 + (1 << (N - 10)));
        let result = 16 * batch;
        let fixed = p + 16 * N + result;
        for fresh in ordered([false, true]) {
            let group = if fresh { "fresh" } else { "prepared" };
            let factor = (!fresh).then(|| gpu.prepare_factor(&point, 10).unwrap());
            for treatment in ordered(["cpu", "panels", "workers4", "default"]) {
                if !fresh && matches!(treatment, "cpu" | "workers4") {
                    continue;
                }
                gpu.clear();
                let id = format!("{group}/n{N}/b{batch}/{treatment}");
                let peak = fixed
                    + match treatment {
                        "cpu" => weights,
                        "panels" => weights + 96,
                        // The combined vector is allocated before the workers
                        // start. Their four output vectors total one more result.
                        // Exclude OS thread stacks and runtime metadata.
                        "workers4" => WORKERS * (weights + 96) + result,
                        "default" => weights + p + p / 8,
                        _ => unreachable!(),
                    };
                sustained(&id, peak, &expected, || {
                    let input = black_box(words.as_slice());
                    let r = black_box(point.as_slice());
                    let output = match (treatment, &factor) {
                        ("cpu" | "panels", None) => {
                            let values = evaluate_packed_cpu(input, r, treatment == "panels");
                            return (values.unwrap(), None);
                        }
                        ("workers4", None) => return (four_workers(input, r), None),
                        ("panels", Some(f)) => {
                            return (f.evaluate_panels_cpu(input).unwrap(), None);
                        }
                        ("default", Some(f)) => gpu.evaluate_packed_prepared(input, f),
                        ("default", None) => gpu.evaluate_packed(input, r),
                        _ => unreachable!(),
                    }
                    .unwrap();
                    (output, gpu.gpu_seconds())
                });
            }
        }
        gpu.clear();
    }
}
