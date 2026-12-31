//! Differential checks of fixed-access, pooled degree-128 maps.

#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use kyet_metal::{Direction::*, Error, MetalContext};

#[test]
#[ignore = "requires an Apple GPU"]
fn all_columns_round_trips_and_reuse() {
    let mut gpu = MetalContext::new().unwrap();
    let mut input = vec![0; 2 * 131];
    for bit in 0..128 {
        input[2 * bit + bit / 64] = 1 << (bit % 64);
    }
    input[256..260].copy_from_slice(&[u64::MAX, u64::MAX, 42, 1 << 63]);
    for (forward, reverse) in [
        (BinaryToQuadratic, QuadraticToBinary),
        (QuadraticToBinary, BinaryToQuadratic),
    ] {
        for count in [1, 31, 32, 33, 128, 131] {
            gpu.clear();
            let words = &input[..2 * count];
            let mut expected = vec![0; words.len()];
            forward.cpu(words, &mut expected, false);
            // A prior public table must be replaced before fixed scanning.
            gpu.prepare_conversion(forward, true).unwrap();
            let image = gpu.scan128(forward, words).unwrap();
            assert_eq!(image, expected);
            assert_eq!(gpu.scan128_control(forward, words).unwrap(), expected);
            assert_eq!(gpu.scan128(reverse, &image).unwrap(), words);
            assert_eq!(
                gpu.retained_bytes(),
                2048 + 2 * std::mem::size_of_val(words)
            );

            // Reusing a dirty output must overwrite every word.
            let zero = vec![0; words.len()];
            assert_eq!(gpu.scan128(forward, &zero).unwrap(), zero);
        }
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn empty_and_invalid_shapes() {
    let mut gpu = MetalContext::new().unwrap();
    for scan in [MetalContext::scan128, MetalContext::scan128_control] {
        assert!(scan(&mut gpu, QuadraticToBinary, &[]).unwrap().is_empty());
        for (direction, input) in [
            (QuadraticToBinary, &[0][..]),
            (BinaryToQuadratic, &[1, 2, 3]),
            (TowerToBinary, &[1, 2]),
            (BinaryToTower, &[]),
        ] {
            assert_eq!(scan(&mut gpu, direction, input), Err(Error::Shape));
        }
    }
    assert_eq!(gpu.retained_bytes(), 0);
}
