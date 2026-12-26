//! Differential checks of all fixed-address scan configurations.

#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use kyet_metal::{Direction::*, Error, MetalContext};

#[test]
#[ignore = "requires an Apple GPU"]
fn all_columns_partial_fanouts_and_pool_reuse() {
    let mut gpu = MetalContext::new().unwrap();
    let mut words = vec![0u64; 2 * 259];
    for bit in 0..128 {
        words[2 * bit + bit / 64] = 1 << (bit % 64);
    }
    words[256..260].copy_from_slice(&[0, 0, u64::MAX, u64::MAX]);
    let mut state = 42u64;
    for word in &mut words[260..] {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        *word = state;
    }
    for direction in [QuadraticToBinary, BinaryToQuadratic] {
        let mut expected = vec![0; words.len()];
        direction.cpu(&words, &mut expected, false);
        for n in [1, 2, 3, 128, 257, 258, 259] {
            gpu.clear();
            gpu.prepare_conversion(direction, true).unwrap();
            let input = &words[..2 * n];
            for variant in 0..18 {
                let out = gpu.scan_variant(direction, input, variant).unwrap();
                assert_eq!(out, expected[..2 * n], "{direction:?} n={n} v={variant}");
                assert_eq!(gpu.retained_bytes(), 2048 + 32 * n);
            }
        }
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn validates_shape_and_variant_before_dispatch() {
    let mut gpu = MetalContext::new().unwrap();
    assert!(
        gpu.scan_variant(QuadraticToBinary, &[], 17)
            .unwrap()
            .is_empty()
    );
    for (d, x, v) in [
        (BinaryToQuadratic, &[7][..], 0),
        (QuadraticToBinary, &[0, 1], 18),
        (QuadraticToBinary, &[], usize::MAX),
        (BinaryToTower, &[0, 1], 1),
        (TowerToBinary, &[0, 1], 8),
    ] {
        assert_eq!(gpu.scan_variant(d, x, v), Err(Error::Shape));
    }
    assert_eq!(gpu.retained_bytes(), 0);
    assert_eq!(gpu.gpu_seconds(), None);
}
