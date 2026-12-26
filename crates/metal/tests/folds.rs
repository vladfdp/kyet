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
            let out = gpu.karatsuba(&batch, r).unwrap().unwrap();
            assert_eq!(gpu.read(&out).unwrap(), expected);
            gpu.release(out).unwrap();
            for wide in [false, true] {
                let out = gpu.reference(&batch, r, wide).unwrap().unwrap();
                assert_eq!(gpu.read(&out).unwrap(), expected);
                gpu.release(out).unwrap();
            }
        }
        assert_eq!(gpu.read(&batch).unwrap(), tables);
    }
}
