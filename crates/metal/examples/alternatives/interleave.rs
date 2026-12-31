//! Matched steady-state calls on the original two-table Criterion fixture.
use super::*;

pub(super) fn run(gpu: &mut MetalContext) {
    let mut rng = Inputs::new(42);
    let tables: Vec<_> = (0..2)
        .map(|_| Table::from_evaluations(rng.table(1 << 16, binary64)).unwrap())
        .collect();
    let point = rng.table(16, quadratic128);
    let expected = cpu(&tables, &point);

    // Independent queues and exact-size pools prevent the release cases
    // from donating an input allocation to either drop case.
    gpu.clear();
    let mut extra: Vec<_> = (0..5).map(|_| MetalContext::new().unwrap()).collect();
    let mut contexts: Vec<_> = std::iter::once(gpu).chain(extra.iter_mut()).collect();
    let resident = [
        contexts[4].pack(&tables).unwrap(),
        contexts[5].pack(&tables).unwrap(),
    ];
    let names = [
        "trial-drop",
        "default-drop",
        "trial-release",
        "tables",
        "trial-resident",
        "default-resident",
        "cpu",
    ];

    // Per-call payloads exclude inactive contexts and the validation oracle.
    let s = 8 * 2 << 16;
    let fixed = s + 16 * (16 + 2);
    let trial = fixed + s + 3 * s / 2;
    let pooled = 16 * (512 + 2 * 128);
    let default = fixed + s + pooled + 16 * 128;
    let peaks = [
        trial,
        default,
        trial,
        default,
        trial,
        default,
        fixed + s / 2,
    ];
    let retained = [3 * s / 2, pooled, 5 * s / 2, s + pooled, 3 * s / 2, pooled];

    let dry = smoke();
    let reverse = std::env::args().any(|a| a == "--reverse");
    let mut rows = Vec::with_capacity(14 * 7 * 9);
    for block in 0..if dry { 2 } else { 14 } {
        // Every arm visits each position twice. Each rotation and its
        // reverse keep paired calls adjacent, wrapping into the next sample.
        let mut order = [0usize, 1, 2, 3, 4, 5, 6];
        order.rotate_left(block / 2);
        if reverse ^ (block % 2 == 1) {
            order.reverse();
        }
        // One preliminary call, then recorded warm-up 0 and samples 1..=8.
        for pass in 0..if dry { 2 } else { 10 } {
            for arm in order {
                let start = Instant::now();
                let p = black_box(&point);
                let (actual, interval) = if arm == 6 {
                    (cpu(black_box(&tables), p), None)
                } else {
                    let ctx = &mut contexts[arm];
                    let out = match arm {
                        0..=2 => {
                            let batch = ctx.pack(black_box(&tables)).unwrap();
                            let result = if arm == 1 {
                                ctx.evaluate_ext(&batch, p)
                            } else {
                                ctx.trial(&batch, p, Default::default())
                            }
                            .unwrap();
                            if arm == 2 {
                                ctx.release(batch).unwrap();
                            } else {
                                drop(batch);
                            }
                            result
                        }
                        3 => ctx.evaluate_tables(black_box(&tables), p).unwrap(),
                        4 => ctx
                            .trial(black_box(&resident[0]), p, Default::default())
                            .unwrap(),
                        5 => ctx.evaluate_ext(black_box(&resident[1]), p).unwrap(),
                        _ => unreachable!(),
                    };
                    (out, ctx.gpu_seconds())
                };
                let wall = start.elapsed().as_nanos();
                assert_eq!(actual, expected, "block {block} arm {}", names[arm]);
                if arm != 6 {
                    assert_eq!(
                        contexts[arm].retained_bytes(),
                        retained[arm],
                        "{}",
                        names[arm]
                    );
                }
                if !dry && pass > 0 {
                    let device = (interval.unwrap_or_default() * 1e9).round() as u64;
                    rows.push((block, arm, wall, device, pass - 1));
                }
            }
        }
    }
    for (block, arm, wall, device, sample) in rows {
        println!(
            "interleave/b{block:02}/{}\t{wall}\t{device}\t{}\t{sample}",
            names[arm], peaks[arm]
        );
    }
}
