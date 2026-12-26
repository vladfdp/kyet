//! Matched CPU and cached-map GPU basis changes at six input lengths.
//! Both paths include output allocation and return ordinary Rust words.

use super::{Inputs, measure, reverse};
use kyet_metal::{Direction, MetalContext};
use std::hint::black_box;

pub(super) fn run(gpu: &mut MetalContext) {
    use Direction::*;
    let mut cases = Vec::new();
    for (name, direction) in [
        ("b64-t64", BinaryToTower),
        ("t64-b64", TowerToBinary),
        ("q128-b128", QuadraticToBinary),
        ("b128-q128", BinaryToQuadratic),
    ] {
        for public in [false, true] {
            for count in [4096, 16_384, 32_768, 65_536, 131_072, 262_144] {
                cases.push((name, direction, public, count));
            }
        }
    }
    let mut paths = ["cpu", "gpu"];
    if reverse() {
        cases.reverse();
        paths.reverse();
    }

    for (name, direction, public, count) in cases {
        let mode = if public { "public" } else { "scan" };
        let input = Inputs::new(42).table(count * direction.width(), Inputs::word);
        let bytes = 8 * input.len();
        let mut expected = vec![0; input.len()];
        direction.cpu(&input, &mut expected, false);
        for path in paths {
            let id = format!("cross/{name}/{mode}/{count}/{path}");
            let check = |out: &Vec<u64>| assert_eq!(*out, expected, "{id}");
            gpu.clear();
            if path == "cpu" {
                measure(
                    &id,
                    2 * bytes,
                    || {
                        let mut out = vec![0; input.len()];
                        direction.cpu(black_box(&input), &mut out, public);
                        (out, None)
                    },
                    check,
                );
            } else {
                // Only the basis map persists. Each invocation still pays for
                // two shared buffers, both boundary copies and the CPU wait.
                gpu.prepare_conversion(direction, public).unwrap();
                let peak = 4 * bytes + gpu.retained_bytes();
                measure(
                    &id,
                    peak,
                    || {
                        let out = gpu
                            .convert_fresh(direction, black_box(&input), public)
                            .unwrap();
                        (out, gpu.gpu_seconds())
                    },
                    check,
                );
            }
        }
    }
    gpu.clear();
}
