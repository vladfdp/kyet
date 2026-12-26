//! Direct evaluation treats each vanishing polynomial as a product of roots.
//! It uses neither the twiddle recurrence nor the FFT butterflies.

use kyet_field::{Binary64, Field};
use kyet_metal::{Error, additive::AdditivePlan};

fn word(value: u64) -> Binary64 {
    Binary64::from_bits(value).unwrap()
}

fn vanishing(i: usize, x: Binary64) -> Binary64 {
    (0..1u64 << i).fold(Binary64::ONE, |value, root| value * (x + word(root)))
}

fn direct(coefficients: &[Binary64]) -> Vec<Binary64> {
    let n = coefficients.len().ilog2() as usize;
    (0..coefficients.len())
        .map(|j| {
            let x = word(j as u64);
            let factors: Vec<_> = (0..n)
                .map(|i| vanishing(i, x) / vanishing(i, word(1 << i)))
                .collect();
            let mut value = Binary64::ZERO;
            for (k, &c) in coefficients.iter().enumerate() {
                let mut term = c;
                for (i, &factor) in factors.iter().enumerate() {
                    if k & (1 << i) != 0 {
                        term *= factor;
                    }
                }
                value += term;
            }
            value
        })
        .collect()
}

fn fixture(n: usize) -> Vec<Binary64> {
    let mut state = 42u64;
    (0..1usize << n)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            word(state)
        })
        .collect()
}

#[test]
fn normalized_basis_and_domain_order() {
    // At 0,1,2,3 the normalized second factor has values 0,0,1,1.
    // The four basis functions are 1, X, u_1 and X*u_1.
    let plan = AdditivePlan::new(2).unwrap();
    assert_eq!(plan.twiddles(), &[0, 0, 2].map(word));
    assert_eq!(
        plan.transform(&[1, 2, 3, 4].map(word)).unwrap(),
        [1, 3, 14, 8].map(word)
    );

    for n in 0..=5 {
        let plan = AdditivePlan::new(n).unwrap();
        assert_eq!(plan.len(), 1 << n);
        assert_eq!(plan.twiddles().len(), plan.len() - 1);
        let input = fixture(n);
        assert_eq!(plan.transform(&input).unwrap(), direct(&input));
        for k in 0..plan.len() {
            let mut unit = vec![Binary64::ZERO; plan.len()];
            unit[k] = Binary64::ONE;
            assert_eq!(plan.transform(&unit).unwrap(), direct(&unit), "n={n} k={k}");
        }
    }
}

#[test]
fn rejects_bad_sizes_and_preserves_input() {
    assert!(matches!(AdditivePlan::new(32), Err(Error::Limit)));
    assert!(matches!(AdditivePlan::new(usize::MAX), Err(Error::Limit)));
    let plan = AdditivePlan::new(3).unwrap();
    for len in [0, 1, 7, 9, 16] {
        assert_eq!(plan.transform(&vec![Binary64::ONE; len]), Err(Error::Shape));
    }
    let input = fixture(3);
    let output = plan.transform(&input).unwrap();
    assert_eq!(input, fixture(3));
    assert_eq!(plan.transform(&input).unwrap(), output);
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
#[ignore = "requires an Apple GPU"]
fn additive_metal_matches_roots_and_cpu_across_reuse() {
    use kyet_metal::MetalContext;

    let mut gpu = MetalContext::new().unwrap();
    let mut other = MetalContext::new().unwrap();
    for n in [0, 1, 2, 5, 6, 9, 16, 20] {
        let plan = AdditivePlan::new(n).unwrap();
        let prepared = gpu.prepare_additive(&plan).unwrap();
        let mut input = fixture(n);
        assert_eq!(other.additive_fft(&prepared, &input), Err(Error::Context));
        assert_eq!(gpu.additive_fft(&prepared, &[]), Err(Error::Shape));

        gpu.clear();
        for _ in 0..2 {
            let actual = gpu.additive_fft(&prepared, &input).unwrap();
            assert_eq!(actual, plan.transform(&input).unwrap(), "n={n}");
            if n <= 5 {
                assert_eq!(actual, direct(&input));
            }
            let retained = if n == 0 { 0 } else { plan.len() * 8 };
            assert_eq!(gpu.retained_bytes(), retained);
            input.reverse();
        }
    }
}
