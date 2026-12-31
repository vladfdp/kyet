//! Cross-check table bit planes, packed words, and dense Boolean tables.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use kyet_field::{Binary64, Field, Quadratic128};
use kyet_metal::{Error, MetalContext};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Table, MultilinearPoly};

#[test]
#[ignore = "requires an Apple GPU"]
fn sliced_panels_match_dense_folds_and_packed_inputs() {
    let mut gpu = MetalContext::new().unwrap();
    let mut state = 42u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for (n, panels) in [(10, 1), (12, 3), (16, 1)] {
        let size = 1usize << n;
        let words: Vec<_> = (0..panels * size).map(|_| next() as u32).collect();
        let point: Vec<_> = (0..n)
            .map(|_| {
                Quadratic128::new(
                    Binary64::from_bits(next()).unwrap(),
                    Binary64::from_bits(next()).unwrap(),
                )
            })
            .collect();

        let mut expected = Vec::new();
        let mut packed = vec![0u32; words.len()];
        for (panel, rows) in words.chunks_exact(size).enumerate() {
            for lane in 0..32 {
                let mut dense = Vec::with_capacity(size);
                for (i, &word) in rows.iter().enumerate() {
                    let bit = (word >> lane) & 1;
                    packed[(32 * panel + lane) * (size / 32) + i / 32] |= bit << (i % 32);
                    dense.push(Binary64::from_bits(u64::from(bit)).unwrap());
                }
                let table = Table::from_evaluations(dense).unwrap();
                expected.push(table.evaluate_ext(&point).unwrap());
            }
        }

        gpu.clear();
        let factor = gpu.prepare_factor(&point, 10).unwrap();
        assert_eq!(factor.evaluate_sliced_cpu(&words).unwrap(), expected);
        assert_eq!(gpu.evaluate_sliced(&words, &point).unwrap(), expected);
        let sliced = gpu.evaluate_sliced_prepared(&words, &factor).unwrap();
        assert_eq!(sliced, expected);
        let ordinary = gpu.evaluate_packed_prepared(&packed, &factor).unwrap();
        assert_eq!(sliced, ordinary);
        assert_eq!(gpu.retained_bytes(), 4 * words.len() + words.len() / 2);
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn transpose_preserves_each_lane_and_boundary_bit() {
    let mut gpu = MetalContext::new().unwrap();
    let mut words = vec![0u32; 2048];
    for (index, word) in words.iter_mut().enumerate() {
        *word = 1 << ((13 * index + 7) % 32);
    }
    words[1023] = 0xff00_aa55;
    words[1024] = 0;
    words[2047] = u32::MAX;
    for index in (0usize..32).chain([32, 255, 256, 511, 512, 1023, 1024, 2047]) {
        let point: Vec<_> = (0..11)
            .map(|bit| {
                if index & (1 << bit) != 0 {
                    Quadratic128::ONE
                } else {
                    Quadratic128::ZERO
                }
            })
            .collect();
        let result = gpu.evaluate_sliced(&words, &point).unwrap();
        assert_eq!(result.len(), 32);
        for (table, &value) in result.iter().enumerate() {
            let expected = if words[index] & (1 << table) == 0 {
                Quadratic128::ZERO
            } else {
                Quadratic128::ONE
            };
            assert_eq!(value, expected, "index={index}, table={table}");
        }
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn invalid_sliced_panels_and_foreign_handles_fail_before_dispatch() {
    let mut gpu = MetalContext::new().unwrap();
    let mut other = MetalContext::new().unwrap();
    let point = [Quadratic128::ONE; 27];
    let factor = gpu.prepare_factor(&point[..10], 10).unwrap();
    for count in [0, 1, 32, 1023, 1025, 2047] {
        let words = vec![0; count];
        assert_eq!(gpu.evaluate_sliced(&words, &point[..10]), Err(Error::Shape));
        assert_eq!(
            gpu.evaluate_sliced_prepared(&words, &factor),
            Err(Error::Shape)
        );
        assert_eq!(factor.evaluate_sliced_cpu(&words), Err(Error::Shape));
    }
    let complete = vec![0; 1024];
    for n in [0, 9, 27] {
        assert_eq!(
            gpu.evaluate_sliced(&complete, &point[..n]),
            Err(Error::Shape)
        );
    }
    let wrong = gpu.prepare_factor(&point[..10], 9).unwrap();
    assert_eq!(
        gpu.evaluate_sliced_prepared(&complete, &wrong),
        Err(Error::Shape)
    );
    assert_eq!(wrong.evaluate_sliced_cpu(&complete), Err(Error::Shape));
    assert_eq!(
        other.evaluate_sliced_prepared(&complete, &factor),
        Err(Error::Context)
    );
    assert_eq!(gpu.gpu_seconds(), None);
    assert_eq!(other.gpu_seconds(), None);
}
