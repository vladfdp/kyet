//! MT12 and MT13. Peak counts include input, returned payload, Metal storage
//! and active maps. Oracle arrays and read-only library constants are excluded.

use super::{Inputs, measure, reverse};
use kyet_field::{Binary64, Quadratic128};
use kyet_metal::{Direction, MetalContext, one_product};
use kyet_polynomial::equality_hypercube;
use std::{cell::RefCell, hint::black_box};

fn order<T, const N: usize>(mut items: [T; N]) -> [T; N] {
    if reverse() {
        items.reverse();
    }
    items
}

fn equality(gpu: &mut MetalContext, n: usize) {
    let point = Inputs::new(42).table(n, |rng| {
        let lo = Binary64::from_bits(rng.word()).unwrap();
        let hi = Binary64::from_bits(rng.word()).unwrap();
        Quadratic128::new(lo, hi)
    });
    let expected = equality_hypercube(&point).unwrap();
    let output_bytes = 16 * expected.len();
    for variant in order(["cpu", "one_product", "gpu"]) {
        gpu.clear();
        let peak = 16 * n + output_bytes * if variant == "gpu" { 2 } else { 1 };
        measure(
            &format!("equality/n{n}/{variant}"),
            peak,
            || {
                let input = black_box(&point);
                match variant {
                    "cpu" => (equality_hypercube(input).unwrap(), None),
                    "one_product" => (one_product(input), None),
                    "gpu" => (gpu.equality(input).unwrap(), gpu.gpu_seconds()),
                    _ => unreachable!(),
                }
            },
            |result| assert_eq!(*result, expected),
        );
    }
}

fn conversion(gpu: &mut MetalContext, label: &str, direction: Direction, public: bool) {
    let mode = if public { "public" } else { "scan" };
    let width = direction.width();
    let input = Inputs::new(42).table(65_536 * width, Inputs::word);
    let bytes = 8 * input.len();
    let mut expected = vec![0; input.len()];
    direction.cpu(&input, &mut expected, false);
    let columns = 512 * width * width;
    let map_bytes = if public { 32 * columns } else { columns };
    for variant in order(["cpu", "cpu_prealloc", "map", "prepare", "fresh", "gpu"]) {
        gpu.clear();
        let name = format!("convert/{label}/{mode}/{variant}");
        match variant {
            "cpu" => measure(
                &name,
                2 * bytes,
                || {
                    let mut out = vec![0; input.len()];
                    direction.cpu(black_box(&input), &mut out, public);
                    (out, None)
                },
                |out| assert_eq!(*out, expected),
            ),
            "cpu_prealloc" => {
                // Both closures share this allocation. The checker borrows
                // it only after the timed mutable borrow has ended.
                let out = RefCell::new(vec![0; input.len()]);
                measure(
                    &name,
                    2 * bytes,
                    || {
                        direction.cpu(black_box(&input), &mut out.borrow_mut(), public);
                        ((), None)
                    },
                    |_| assert_eq!(*out.borrow(), expected),
                );
            }
            "map" => {
                let oracle = direction.map(public);
                let peak = map_bytes + if public { columns } else { 0 };
                measure(
                    &name,
                    peak,
                    || (black_box(direction).map(public), None),
                    |out| assert_eq!(*out, oracle),
                );
            }
            "prepare" => {
                // Time replacement, construction and upload. Validate every
                // upload with an untimed conversion using the cached map.
                let context = RefCell::new(&mut *gpu);
                measure(
                    &name,
                    2 * map_bytes,
                    || {
                        let mut ctx = context.borrow_mut();
                        ctx.clear();
                        ctx.prepare_conversion(direction, public).unwrap();
                        ((), None)
                    },
                    |_| {
                        let mut ctx = context.borrow_mut();
                        assert_eq!(
                            ctx.convert_fresh(direction, &input, public).unwrap(),
                            expected
                        );
                    },
                );
            }
            "fresh" | "gpu" => {
                if variant == "gpu" {
                    gpu.prepare_conversion(direction, public).unwrap();
                }
                measure(
                    &name,
                    4 * bytes + map_bytes,
                    || {
                        if variant == "fresh" {
                            gpu.clear();
                        }
                        let out = gpu
                            .convert_fresh(direction, black_box(&input), public)
                            .unwrap();
                        (out, gpu.gpu_seconds())
                    },
                    |out| assert_eq!(*out, expected),
                );
            }
            _ => unreachable!(),
        }
    }
}

pub(super) fn run(gpu: &mut MetalContext) {
    use Direction::*;
    for n in order([16, 20]) {
        equality(gpu, n);
    }
    for (label, direction) in order([
        ("b64-t64", BinaryToTower),
        ("t64-b64", TowerToBinary),
        ("q128-b128", QuadraticToBinary),
        ("b128-q128", BinaryToQuadratic),
    ]) {
        for public in order([false, true]) {
            conversion(gpu, label, direction, public);
        }
    }
    gpu.clear();
}
