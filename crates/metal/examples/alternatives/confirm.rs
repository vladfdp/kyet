//! Same-call comparisons on held-out inputs. Keep each preparation policy separate.
use super::*;
use kyet_metal::evaluate_packed_cpu;

fn packed(gpu: &mut MetalContext, n: usize, b: usize) {
    let mut rng = Inputs::new(309);
    let words = rng.table(b << (n - 5), |g| g.word() as u32);
    let point = rng.table(n, quadratic128);
    let expected = evaluate_packed_cpu(&words, &point, false).unwrap();
    let p = 4 * words.len();
    let fixed = p + 16 * (n + b + 1024 + (1 << (n - 10)));
    for fresh in ordered([false, true]) {
        let group = if fresh { "fresh" } else { "prepared" };
        let factor = (!fresh).then(|| gpu.prepare_factor(&point, 10).unwrap());
        for treatment in ordered(["cpu", "panels", "default", "wide"]) {
            if fresh && treatment == "wide" {
                continue;
            }
            gpu.clear();
            let id = format!("{group}/n{n}/b{b}/{treatment}");
            let peak = fixed
                + match treatment {
                    "cpu" => 0,
                    "panels" => 96,
                    _ => p + p / 8,
                };
            bench(&id, peak, &expected, || {
                let w = black_box(&words);
                let out = match (treatment, &factor) {
                    ("cpu" | "panels", None) => {
                        return (
                            evaluate_packed_cpu(w, black_box(&point), treatment == "panels")
                                .unwrap(),
                            None,
                        );
                    }
                    ("cpu", Some(f)) => return (f.evaluate_packed_cpu(w).unwrap(), None),
                    ("panels", Some(f)) => return (f.evaluate_panels_cpu(w).unwrap(), None),
                    ("wide", Some(f)) => gpu.evaluate_packed_wide(w, f),
                    ("default", Some(f)) => gpu.evaluate_packed_prepared(w, f),
                    ("default", None) => gpu.evaluate_packed(w, black_box(&point)),
                    _ => unreachable!(),
                }
                .unwrap();
                (out, gpu.gpu_seconds())
            });
        }
    }
}

fn conversion(gpu: &mut MetalContext, direction: Direction, n: usize) {
    let input = Inputs::new(309).table(2 << n, Inputs::word);
    let s = 8 * input.len();
    let mut expected = vec![0; input.len()];
    direction.cpu(&input, &mut expected, false);
    for treatment in ordered(["cpu", "fresh", "pooled", "default"]) {
        gpu.clear();
        let id = format!("mapcheck/{direction:?}/n{n}/{treatment}");
        if treatment == "cpu" {
            bench(&id, 2 * s, &expected, || {
                let mut out = vec![0; input.len()];
                direction.cpu(black_box(&input), &mut out, false);
                (out, None)
            });
        } else {
            gpu.prepare_conversion(direction, false).unwrap();
            bench(&id, 4 * s + 2048, &expected, || {
                let x = black_box(&input);
                let out = match treatment {
                    "fresh" => gpu.convert_fresh(direction, x, false),
                    "pooled" => gpu.scan128_control(direction, x),
                    "default" => gpu.convert(direction, x, false),
                    _ => unreachable!(),
                }
                .unwrap();
                (out, gpu.gpu_seconds())
            });
        }
    }
}

pub(super) fn run(gpu: &mut MetalContext) {
    for (n, b) in ordered([(16, 2), (18, 64), (20, 32), (20, 64), (20, 128)]) {
        if smoke() && b != 2 && n != 18 {
            continue;
        }
        packed(gpu, n, b);
    }
    for n in ordered([18, 19, 20]) {
        if smoke() && n != 18 {
            continue;
        }
        for d in ordered([Direction::QuadraticToBinary, Direction::BinaryToQuadratic]) {
            conversion(gpu, d, n);
        }
    }
}
