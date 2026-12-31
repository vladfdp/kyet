//! Resident packed tables, reusable weights and point-major results.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use kyet_field::{Binary64, Field, Quadratic128};
use kyet_metal::{Error, MetalContext, PackedTables};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Table, MultilinearPoly};

fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

fn point(n: usize, state: &mut u64) -> Vec<Quadratic128> {
    (0..n)
        .map(|_| {
            Quadratic128::new(
                Binary64::from_bits(next(state)).unwrap(),
                Binary64::from_bits(next(state)).unwrap(),
            )
        })
        .collect()
}

// Expand the LSB-first Boolean tables and fold on the CPU without split weights.
fn dense(words: &[u32], point: &[Quadratic128]) -> Vec<Quadratic128> {
    words
        .chunks_exact(1 << (point.len() - 5))
        .map(|table| {
            let entries = (0..1 << point.len())
                .map(|i| {
                    if table[i / 32] & (1 << (i % 32)) == 0 {
                        Binary64::ZERO
                    } else {
                        Binary64::ONE
                    }
                })
                .collect();
            Table::from_evaluations(entries)
                .unwrap()
                .evaluate_ext(point)
                .unwrap()
        })
        .collect()
}

#[test]
#[ignore = "requires an Apple GPU"]
fn one_pack_supports_changing_points_and_point_major_batches() {
    let mut gpu = MetalContext::new().unwrap();
    let mut state = 309;
    for (n, count) in [(10usize, 1usize), (10, 33), (11, 5), (16, 2)] {
        let mut words: Vec<_> = (0..count << (n - 5))
            .map(|_| next(&mut state) as u32)
            .collect();
        let points: Vec<_> = (0..3).map(|_| point(n, &mut state)).collect();
        let expected: Vec<_> = points.iter().map(|p| dense(&words, p)).collect();
        let factors: Vec<_> = points
            .iter()
            .map(|p| gpu.prepare_factor(p, 10).unwrap())
            .collect();
        let partials = words.len() / 2;
        gpu.clear();
        let batch: PackedTables = gpu.pack_bits(&words, n).unwrap();
        assert_eq!(batch.shape(), (count, 1 << n));
        assert_eq!(batch.capacity_bytes(), 4 * words.len());
        assert_eq!(gpu.retained_bytes(), 0);
        // The resident copy is independent of the caller and survives pool clears.
        words.fill(0);
        for i in [0, 1, 2, 0] {
            let got = gpu.evaluate_bits_resident(&batch, &factors[i]).unwrap();
            assert_eq!(got, expected[i], "n={n} tables={count} point={i}");
            assert_eq!(gpu.retained_bytes(), partials);
        }
        let one = gpu.evaluate_bits_many(&batch, &factors[..1]).unwrap();
        assert_eq!(one, expected[..1]);
        assert_eq!(gpu.retained_bytes(), partials);
        gpu.clear();
        assert_eq!(gpu.evaluate_bits_many(&batch, &factors).unwrap(), expected);
        assert_eq!(gpu.retained_bytes(), 3 * partials);
        // Permuting points must overwrite all previous partials in the new order.
        let mut reversed = factors;
        reversed.reverse();
        let got = gpu.evaluate_bits_many(&batch, &reversed).unwrap();
        assert_eq!(got, expected.into_iter().rev().collect::<Vec<_>>());
        assert_eq!(gpu.retained_bytes(), 3 * partials);
        gpu.release_bits(batch).unwrap();
        assert_eq!(gpu.retained_bytes(), 4 * words.len() + 3 * partials);
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn repacking_overwrites_the_released_buffer_and_updates_its_shape() {
    let mut gpu = MetalContext::new().unwrap();
    let mut state = 42;
    // The same 192 words describe either six one-row or three two-row tables.
    for (i, (n, word, answer)) in [
        (10, u32::MAX, Quadratic128::ONE),
        (11, 0, Quadratic128::ZERO),
        (11, u32::MAX, Quadratic128::ONE),
        (10, 0, Quadratic128::ZERO),
    ]
    .into_iter()
    .enumerate()
    {
        let words = [word; 192];
        let count = words.len() >> (n - 5);
        let factor = gpu.prepare_factor(&point(n, &mut state), 10).unwrap();
        let batch = gpu.pack_bits(&words, n).unwrap();
        assert_eq!(batch.shape(), (count, 1 << n));
        assert_eq!(batch.capacity_bytes(), 768);
        assert_eq!(gpu.retained_bytes(), if i == 0 { 0 } else { 96 });
        let result = gpu.evaluate_bits_resident(&batch, &factor).unwrap();
        assert_eq!(result, vec![answer; count]);
        assert_eq!(gpu.retained_bytes(), 96);
        gpu.release_bits(batch).unwrap();
        assert_eq!(gpu.retained_bytes(), 768 + 96);
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn live_batches_are_independent_and_many_points_respect_the_pool_bound() {
    let mut gpu = MetalContext::new().unwrap();
    let mut state = 101;
    let factors: Vec<_> = (0..5)
        .map(|_| gpu.prepare_factor(&point(10, &mut state), 10).unwrap())
        .collect();
    let ones = gpu.pack_bits(&[u32::MAX; 32], 10).unwrap();
    let zeros = gpu.pack_bits(&[0; 32], 10).unwrap();
    for (batch, value) in [(&ones, Quadratic128::ONE), (&zeros, Quadratic128::ZERO)] {
        let answers = gpu.evaluate_bits_many(batch, &factors).unwrap();
        assert_eq!(answers, vec![vec![value]; 5]);
        // Five partials are live at dispatch. Only four fit in the pool.
        assert_eq!(gpu.retained_bytes(), 4 * 16);
    }
    drop(zeros);
    assert_eq!(gpu.retained_bytes(), 4 * 16);
    gpu.release_bits(ones).unwrap();
    assert_eq!(gpu.retained_bytes(), 3 * 16 + 128);
}

#[test]
#[ignore = "requires an Apple GPU"]
fn maximum_shape_agrees_with_a_sparse_indicator_oracle() {
    let mut gpu = MetalContext::new().unwrap();
    let mut state = 123;
    let n = 26;
    let mut words = vec![0u32; 1 << (n - 5)];
    let p = point(n, &mut state);
    let mut expected = Quadratic128::ZERO;
    // Sum the multilinear indicators of the selected vertices directly.
    for index in [0usize, 31, 32, 63, 1023, 1024, 1 << 25, (1 << n) - 1] {
        words[index / 32] |= 1 << (index % 32);
        expected += p
            .iter()
            .enumerate()
            .fold(Quadratic128::ONE, |acc, (i, &r)| {
                acc * if index & (1 << i) == 0 {
                    Quadratic128::ONE + r
                } else {
                    r
                }
            });
    }
    let factor = gpu.prepare_factor(&p, 10).unwrap();
    let batch = gpu.pack_bits(&words, n).unwrap();
    assert_eq!(batch.shape(), (1, 1 << n));
    assert_eq!(batch.capacity_bytes(), 1 << 23);
    assert_eq!(
        gpu.evaluate_bits_resident(&batch, &factor).unwrap(),
        [expected]
    );
    assert_eq!(gpu.retained_bytes(), 1 << 20);
}

#[test]
#[ignore = "requires an Apple GPU"]
fn invalid_shapes_and_owners_are_rejected_before_any_dispatch() {
    let mut gpu = MetalContext::new().unwrap();
    let mut other = MetalContext::new().unwrap();
    for n in [0, 5, 9, 27, usize::MAX] {
        assert!(matches!(gpu.pack_bits(&[0; 32], n), Err(Error::Shape)));
    }
    for len in [0, 1, 31, 32, 63, 65, 96, 127, 129] {
        assert!(matches!(
            gpu.pack_bits(&vec![0; len], 11),
            Err(Error::Shape)
        ));
    }
    // The same word count would be valid at n=10 or n=12. The factor must
    // match the packed shape exactly, even if it divides the input evenly.
    let batch = gpu.pack_bits(&[0; 128], 11).unwrap();
    let p = [Quadratic128::ONE; 12];
    let foreign = other.prepare_factor(&p[..11], 10).unwrap();
    assert_eq!(
        other.evaluate_bits_resident(&batch, &foreign),
        Err(Error::Context)
    );
    assert_eq!(
        other.evaluate_bits_many(&batch, std::slice::from_ref(&foreign)),
        Err(Error::Context)
    );
    assert_eq!(
        gpu.evaluate_bits_resident(&batch, &foreign),
        Err(Error::Context)
    );
    assert_eq!(gpu.evaluate_bits_many(&batch, &[]), Err(Error::Shape));
    for (bad, error) in [
        (gpu.prepare_factor(&p[..11], 9).unwrap(), Error::Shape),
        (gpu.prepare_factor(&p[..11], 11).unwrap(), Error::Shape),
        (gpu.prepare_factor(&p[..10], 10).unwrap(), Error::Shape),
        (gpu.prepare_factor(&p, 10).unwrap(), Error::Shape),
        (foreign, Error::Context),
    ] {
        if error == Error::Shape {
            assert_eq!(gpu.evaluate_bits_resident(&batch, &bad), Err(Error::Shape));
        }
        let good = gpu.prepare_factor(&p[..11], 10).unwrap();
        assert_eq!(gpu.evaluate_bits_many(&batch, &[good, bad]), Err(error));
    }
    assert_eq!(other.release_bits(batch), Err(Error::Context));
    for ctx in [&gpu, &other] {
        assert_eq!(ctx.gpu_seconds(), None);
        assert_eq!(ctx.retained_bytes(), 0);
    }
}
