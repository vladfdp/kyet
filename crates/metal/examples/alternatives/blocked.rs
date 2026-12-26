//! Sustained packed-dot comparisons on the 128-table confirmation fixture.

use super::steady::sustained;
use super::*;
use kyet_metal::evaluate_packed_cpu;

const N: usize = 20;
const BATCH: usize = 128;
const ARMS: [&str; 11] = [
    "panels",
    "cpu",
    "default",
    "v7",
    "v8",
    "v9",
    "v10",
    "v11",
    "v12",
    "fresh-panels",
    "fresh-default",
];

// Williams design for an odd number of treatments. The 11 rotations put
// each arm in every position once. Adding their reversals makes each
// ordered pair of distinct arms adjacent exactly twice across 22 processes.
fn treatments() -> Vec<&'static str> {
    let mut option = None;
    for arg in std::env::args() {
        if let Some(value) = arg.strip_prefix("--rotation=") {
            assert!(option.is_none(), "pass --rotation only once");
            option = Some(value.parse::<usize>().expect("use --rotation=0..10"));
        }
    }
    let rotation = option.unwrap_or(0);
    assert!(rotation < ARMS.len(), "use --rotation=0..10");
    let order = [0usize, 1, 10, 2, 9, 3, 8, 4, 7, 5, 6];
    let arms = ordered(order.map(|i| ARMS[(i + rotation) % ARMS.len()]));
    eprintln!("blocked\trotation={rotation}\torder={}", arms.join(","));
    arms
}

/// Checks and times the fixed-access packed variants on native Boolean input.
pub(super) fn run(gpu: &mut MetalContext) {
    let mut rng = Inputs::new(309);
    let words = rng.table(BATCH << (N - 5), |g| g.word() as u32);
    let point = rng.table(N, quadratic128);
    let expected = evaluate_packed_cpu(&words, &point, false).unwrap();
    let p = 4 * words.len();
    let weights = 16 * (1024 + (1 << (N - 10)));
    let fixed = p + weights + 16 * (N + BATCH);
    for arm in treatments() {
        gpu.clear();
        // Keep only this arm's weights alive. Both fresh cases rebuild the
        // factors inside the call, including the host-only panel control.
        let factor = (!arm.starts_with("fresh-")).then(|| gpu.prepare_factor(&point, 10).unwrap());
        let variant = arm.strip_prefix('v').map(|s| s.parse::<usize>().unwrap());
        let extra = match arm {
            "cpu" => 0,
            "panels" | "fresh-panels" => 96,
            "v7" | "v8" | "v9" | "v10" => p + p / 8 + 16 * 1024,
            "default" | "fresh-default" | "v11" | "v12" => p + p / 8,
            _ => unreachable!(),
        };
        let id = format!("blocked/n{N}/b{BATCH}/{arm}");
        sustained(&id, fixed + extra, &expected, || {
            let input = black_box(words.as_slice());
            let r = black_box(point.as_slice());
            let output = match (arm, &factor, variant) {
                ("cpu", Some(f), None) => return (f.evaluate_packed_cpu(input).unwrap(), None),
                ("panels", Some(f), None) => return (f.evaluate_panels_cpu(input).unwrap(), None),
                ("fresh-panels", None, None) => {
                    return (evaluate_packed_cpu(input, r, true).unwrap(), None);
                }
                ("fresh-default", None, None) => gpu.evaluate_packed(input, r),
                ("default", Some(f), None) => gpu.evaluate_packed_prepared(input, f),
                (_, Some(f), Some(v)) => gpu.evaluate_bits_variant(input, f, v),
                _ => unreachable!(),
            }
            .unwrap();
            (output, gpu.gpu_seconds())
        });
    }
    gpu.clear();
}
