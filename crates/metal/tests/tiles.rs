//! Differential checks of grouped masks, register shuffles and CPU handoff.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use kyet_field::{Binary64, Field, Quadratic128};
use kyet_metal::{Error, MetalContext};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Table, MultilinearPoly};

fn word(x: u64) -> Binary64 {
    Binary64::from_bits(x).unwrap()
}

#[test]
#[ignore = "requires an Apple GPU"]
fn grouped_parity_preserves_each_monomial_product() {
    let mut gpu = MetalContext::new().unwrap();
    let inputs = gpu.populate(64, 2, |i, pair| pair[1] = 1 << i).unwrap();
    for j in 0..64 {
        let r = Quadratic128::new(word(1 << j), word(1 << (63 - j)));
        let actual = gpu.evaluate_tiles(&inputs, &[r], 1).unwrap();
        for (i, &v) in actual.iter().enumerate() {
            let x = word(1 << i);
            assert_eq!(
                v,
                Quadratic128::new(x * word(1 << j), x * word(1 << (63 - j)))
            );
        }
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn all_tile_widths_match_on_partial_groups_and_odd_batches() {
    let mut gpu = MetalContext::new().unwrap();
    let mut state = 42u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        word(state)
    };
    for (n, count) in [
        (1usize, 3),
        (2, 5),
        (4, 7),
        (5, 3),
        (6, 3),
        (10, 5),
        (16, 2),
        (20, 1),
    ] {
        let tables: Vec<_> = (0..count)
            .map(|_| Table::from_evaluations((0..1usize << n).map(|_| next()).collect()).unwrap())
            .collect();
        let point: Vec<_> = (0..n).map(|_| Quadratic128::new(next(), next())).collect();
        let expected: Vec<_> = tables
            .iter()
            .map(|t| t.evaluate_ext(&point).unwrap())
            .collect();
        let input = gpu.pack(&tables).unwrap();
        for k in 1..=n.min(6) {
            gpu.clear();
            let grouped = gpu.evaluate_tiles(&input, &point, k).unwrap();
            let control = gpu.evaluate_tiles_control(&input, &point, k).unwrap();
            assert_eq!(grouped, expected, "grouped n={n}, k={k}");
            assert_eq!(control, expected, "control n={n}, k={k}");
            assert_eq!(gpu.retained_bytes(), 16 * count * (1 << (n - k)));
        }
        assert_eq!(gpu.read(&input).unwrap(), tables);
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn tile_vertices_and_rejected_shapes_preserve_the_source() {
    let mut gpu = MetalContext::new().unwrap();
    let mut other = MetalContext::new().unwrap();
    let inputs = gpu
        .populate(3, 64, |j, row| {
            for (i, entry) in row.iter_mut().enumerate() {
                *entry = ((i + 64 * j) as u64) ^ u64::MAX;
            }
        })
        .unwrap();
    for index in 0..64 {
        let point = [1, 2, 4, 8, 16, 32].map(|mask| {
            if index & mask == 0 {
                Quadratic128::ZERO
            } else {
                Quadratic128::ONE
            }
        });
        let result = gpu.evaluate_tiles(&inputs, &point, 6).unwrap();
        for (j, &v) in result.iter().enumerate() {
            let expected = word(((index + 64 * j) as u64) ^ u64::MAX);
            assert_eq!(v, Quadratic128::new(expected, Binary64::ZERO));
        }
    }
    let point = [Quadratic128::ONE; 6];
    for k in [0, 7, usize::MAX] {
        assert_eq!(gpu.evaluate_tiles(&inputs, &point, k), Err(Error::Shape));
    }
    assert_eq!(
        gpu.evaluate_tiles(&inputs, &point[..5], 5),
        Err(Error::Shape)
    );
    assert_eq!(
        other.evaluate_tiles(&inputs, &point, 6),
        Err(Error::Context)
    );
    let singleton = gpu.populate(1, 1, |_, _| {}).unwrap();
    assert_eq!(gpu.evaluate_tiles(&singleton, &[], 1), Err(Error::Shape));
    assert_eq!(
        gpu.read(&inputs).unwrap()[0].evaluations()[0],
        word(u64::MAX)
    );
}
