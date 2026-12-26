//! Differential checks across the message and challenge boundary.

use kyet_field::{Binary64, ExtensionField, Field, Quadratic128};
use kyet_metal::{Error, product_messages};
use kyet_polynomial::MultilinearEvaluationPolynomial as Table;

fn base(x: u64) -> Binary64 {
    Binary64::from_bits(x).unwrap()
}

fn table(words: &[u64]) -> Table<Binary64> {
    Table::from_evaluations(words.iter().copied().map(base).collect()).unwrap()
}

fn fixtures(n: usize) -> Vec<Table<Binary64>> {
    let mut state = 42u64;
    let mut word = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        base(state)
    };
    (0..6)
        .map(|_| Table::from_evaluations((0..1 << n).map(|_| word()).collect()).unwrap())
        .collect()
}

// Expand both linear factors directly, including both cross terms.
fn expanded(pair: &[Table<Binary64>]) -> [Binary64; 3] {
    let a = pair[0].evaluations();
    let b = pair[1].evaluations();
    let mut g = [Binary64::ZERO; 3];
    for i in (0..a.len()).step_by(2) {
        let da = a[i + 1] - a[i];
        let db = b[i + 1] - b[i];
        g[0] += a[i] * b[i];
        g[1] += da * b[i] + a[i] * db;
        g[2] += da * db;
    }
    g
}

fn assert_next_claim(messages: &[[Binary64; 3]], r: Quadratic128, folded: &[Table<Quadratic128>]) {
    assert_eq!(messages.len() * 2, folded.len());
    for (&[c0, c1, c2], pair) in messages.iter().zip(folded.chunks_exact(2)) {
        let g = (r.mul_base(c2).add_base(c1) * r).add_base(c0);
        let dots = pair[0]
            .evaluations()
            .iter()
            .zip(pair[1].evaluations())
            .fold(Quadratic128::ZERO, |s, (&a, &b)| s + a * b);
        assert_eq!(g, dots);
    }
}

#[test]
fn distinguishes_quadratic_product_from_folded_pointwise_product() {
    let h = 1 << 63;
    let input = [
        table(&[0, 1]),
        table(&[1, 0]),
        table(&[0, 1]),
        table(&[0, 1]),
        table(&[h, h]),
        table(&[2, 0]),
    ];
    // X(1+X) vanishes on the Boolean cube, but has two nonzero coefficients.
    assert_eq!(
        product_messages(&input).unwrap(),
        [[0, 1, 1], [0, 0, 1], [0x1b, 0x1b, 0]].map(|g| g.map(base))
    );
}

#[test]
fn rejects_missing_or_incompatible_pairs() {
    for input in [
        vec![],
        vec![table(&[1, 2])],
        vec![table(&[1]), table(&[2])],
        vec![table(&[1, 2]), table(&[1, 2, 3, 4])],
    ] {
        assert_eq!(product_messages(&input), Err(Error::Shape));
    }
}

#[test]
fn claims_before_and_after_binding() {
    for n in [1, 2, 5, 9, 10] {
        let input = fixtures(n);
        let messages = product_messages(&input).unwrap();
        for (pair, &coeffs) in input.chunks_exact(2).zip(&messages) {
            assert_eq!(coeffs, expanded(pair));
            let original = pair[0]
                .evaluations()
                .iter()
                .zip(pair[1].evaluations())
                .fold(Binary64::ZERO, |s, (&a, &b)| s + a * b);
            // g(0) + g(1) cancels both copies of c0.
            assert_eq!(coeffs[1] + coeffs[2], original);
        }
        for r in [
            Quadratic128::ZERO,
            Quadratic128::ONE,
            Quadratic128::new(base(17), base(1 << 63)),
        ] {
            let folded: Vec<_> = input.iter().map(|t| t.fold_ext(r).unwrap()).collect();
            assert_next_claim(&messages, r, &folded);
        }
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
#[ignore = "requires an Apple GPU"]
fn partials_and_consuming_challenge_fold() {
    use kyet_metal::MetalContext;

    let mut gpu = MetalContext::new().unwrap();
    let mut other = MetalContext::new().unwrap();
    for input in [vec![table(&[1, 2])], vec![table(&[1]), table(&[2])]] {
        let packed = gpu.pack(&input).unwrap();
        assert_eq!(gpu.product_messages(&packed), Err(Error::Shape));
    }
    for n in [1, 5, 6, 8, 9, 10, 14] {
        let input = fixtures(n);
        let packed = gpu.pack(&input).unwrap();
        assert_eq!(other.product_messages(&packed), Err(Error::Context));
        let messages = gpu.product_messages(&packed).unwrap();
        let expected: Vec<_> = input.chunks_exact(2).map(expanded).collect();
        assert_eq!(messages, expected);
        assert_eq!(gpu.product_messages(&packed).unwrap(), expected);
        assert_eq!(gpu.read(&packed).unwrap(), input);

        let r = Quadratic128::new(base(13), base(1 << 63));
        let bound = gpu.fold_ext_owned(packed, r).unwrap().unwrap();
        let folded = gpu.read(&bound).unwrap();
        let reference: Vec<_> = input.iter().map(|t| t.fold_ext(r).unwrap()).collect();
        assert_eq!(folded, reference);
        assert_next_claim(&messages, r, &folded);
        gpu.release(bound).unwrap();
    }
}
