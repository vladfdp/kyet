#![cfg(all(target_os = "macos", target_arch = "aarch64"))]
use kyet_field::{Binary64, Field, Quadratic128};
use kyet_metal::{Error, MetalContext};
use kyet_polynomial::MultilinearEvaluationPolynomial as Table;
fn base(x: u64) -> Binary64 {
    Binary64::from_bits(x).unwrap()
}
fn table(x: &[u64]) -> Table<Binary64> {
    Table::from_evaluations(x.iter().copied().map(base).collect()).unwrap()
}

#[test]
#[ignore = "requires an Apple GPU"]
fn boundaries() {
    let mut gpu = MetalContext::new().unwrap();
    let mut other = MetalContext::new().unwrap();
    assert!(matches!(gpu.pack(&[]), Err(Error::Shape)));
    assert!(matches!(
        gpu.pack(&[table(&[0]), table(&[1, 2])]),
        Err(Error::Shape)
    ));
    assert!(matches!(
        gpu.populate(usize::MAX, 2, |_, _| {}),
        Err(Error::Limit)
    ));
    let constant = gpu.pack(&[table(&[3])]).unwrap();
    assert!(
        gpu.fold_ext(&constant, Quadratic128::ONE)
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        other.fold_ext(&constant, Quadratic128::ONE),
        Err(Error::Context)
    ));
    let batch = gpu
        .populate(3, 2, |i, dst| dst.copy_from_slice(&[i as u64, 3]))
        .unwrap();
    assert_eq!(gpu.read(&batch).unwrap()[1], table(&[1, 3]));
    gpu.release(batch).unwrap();
    assert_eq!(gpu.retained_bytes(), 48);
    let next = gpu.populate(3, 2, |_, _| {}).unwrap();
    assert_eq!(gpu.retained_bytes(), 0);
    assert_eq!(gpu.read(&next).unwrap(), vec![table(&[0, 0]); 3]);
}

#[test]
#[ignore = "requires an Apple GPU"]
fn reference_vectors() {
    let mut gpu = MetalContext::new().unwrap();
    let h = 1 << 63;
    let r = Quadratic128::new(base(2), base(h));
    let mut x = 42u64;
    let mut random = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for tables in [
        vec![table(&[0, h, 1, 3]), table(&[0, 1, 1, 0])],
        vec![table(&[1, 3])],
        (0..3)
            .map(|_| table(&(0..1024).map(|_| random()).collect::<Vec<_>>()))
            .collect(),
    ] {
        let batch = gpu.pack(&tables).unwrap();
        for r in [
            r,
            Quadratic128::ZERO,
            Quadratic128::ONE,
            Quadratic128::new(base(0), base(1)),
            Quadratic128::new(base(random()), base(random())),
        ] {
            let expected: Vec<_> = tables.iter().map(|t| t.fold_ext(r).unwrap()).collect();
            compare(&mut gpu, &batch, r, &expected);
        }
        assert_eq!(gpu.read(&batch).unwrap(), tables);
    }
}

use kyet_metal::{Kernel, MetalBatch};
fn compare(
    gpu: &mut MetalContext,
    batch: &MetalBatch<Binary64>,
    r: Quadratic128,
    expected: &[Table<Quadratic128>],
) {
    use Kernel::*;
    for kernel in [
        Ref32,
        Ref64,
        Kara,
        Window(1),
        Window(2),
        Window(4),
        Window(8),
        Window(16),
        Scan,
        Shuffle,
    ] {
        let map = gpu.prepare(kernel, r).unwrap();
        for outputs in [1, 2, 4] {
            let out = gpu
                .fold_prepared_public(batch, &map, 2, outputs, 1)
                .unwrap()
                .unwrap();
            assert_eq!(gpu.read(&out).unwrap(), expected, "{kernel:?}");
            gpu.release(out).unwrap();
        }
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn all_digits() {
    let mut gpu = MetalContext::new().unwrap();
    let mut words = vec![];
    for i in 0..16 {
        for digit in 0..16 {
            words.extend([7, 7 ^ (digit << (4 * i))]);
        }
    }
    let inputs = [table(&words)];
    let batch = gpu.pack(&inputs).unwrap();
    for r in [
        Quadratic128::new(base(2), base(1 << 63)),
        Quadratic128::new(base(u64::MAX), base(17)),
    ] {
        compare(&mut gpu, &batch, r, &[inputs[0].fold_ext(r).unwrap()]);
        assert!(matches!(
            gpu.prepare(Kernel::Window(3), r),
            Err(Error::Shape)
        ));
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn overwrite_pairs() {
    let mut gpu = MetalContext::new().unwrap();
    let r = Quadratic128::new(base(2), base(1 << 63));
    for n in 0..=10 {
        let input: Vec<_> = (0..3)
            .map(|k| table(&(0..1 << n).map(|i| (i << 50) ^ k).collect::<Vec<_>>()))
            .collect();
        let packed = gpu.pack(&input).unwrap();
        let bytes = packed.capacity_bytes();
        let output = gpu.fold_ext_owned(packed, r).unwrap();
        if n == 0 {
            assert!(output.is_none());
            continue;
        }
        let output = output.unwrap();
        assert_eq!(output.capacity_bytes(), bytes);
        let expected: Vec<_> = input.iter().map(|t| t.fold_ext(r).unwrap()).collect();
        assert_eq!(gpu.read(&output).unwrap(), expected);
        gpu.release(output).unwrap();
    }
}
