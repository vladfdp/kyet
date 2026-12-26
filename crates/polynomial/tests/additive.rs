use kyet_field::{
    Binary64 as F, Binary128, BinaryField, ExtensionField, F2, Field, Quadratic128, Tower2, Tower4,
    Tower8, Tower64, Tower128,
};
use kyet_polynomial::{
    AdditiveNtt as Plan, AdditiveNttError as Error, UnivariateCoefficientPolynomial as Poly,
    UnivariateEvaluationPolynomial as Table, UnivariatePoly,
};

fn f(bits: u64) -> F {
    F::from_bits(bits).unwrap()
}

fn samples(n: usize) -> Vec<F> {
    let mut x = 0xeb91de38051ec36bu64;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            f(x)
        })
        .collect()
}

// Direct enumeration and products. No recurrence, butterflies or plan.point().
fn span<B: BinaryField>(basis: &[B]) -> Vec<B> {
    let mut points = vec![B::ZERO];
    for &b in basis {
        for j in 0..points.len() {
            points.push(points[j] + b);
        }
    }
    points
}

fn direct<B: BinaryField>(basis: &[B], x: B, coefficients: &[B]) -> B {
    let mut weights = vec![B::ONE];
    for (i, &b) in basis.iter().enumerate() {
        let subspace = span(&basis[..i]);
        let s = |y: B| subspace.iter().fold(B::ONE, |p, &z| p * (y - z));
        let w = s(x) / s(b);
        for j in 0..weights.len() {
            weights.push(weights[j] * w);
        }
    }
    weights
        .iter()
        .zip(coefficients)
        .fold(B::ZERO, |a, (&w, &c)| a + w * c)
}

fn check<B: BinaryField>(basis: &[B], shift: B, input: &[B]) {
    let plan = Plan::new(basis, shift).unwrap();
    let points = span(basis)
        .into_iter()
        .map(|x| x + shift)
        .collect::<Vec<_>>();
    assert_eq!(basis, plan.basis());
    assert_eq!(shift, plan.shift());
    assert_eq!(plan.point(points.len()), None);
    let mut expected = Vec::new();
    for (j, &x) in points.iter().enumerate() {
        assert_eq!(plan.point(j), Some(x));
        expected.push(direct(basis, x, input));
    }
    let mut actual = input.to_vec();
    plan.forward(&mut actual).unwrap();
    assert_eq!(actual, expected);
    plan.inverse(&mut expected).unwrap();
    assert_eq!(expected, input);

    let poly = Poly::from_coefficients(input.to_vec());
    let horner = points.iter().map(|&x| poly.evaluate(x)).collect::<Vec<_>>();
    assert_eq!(plan.evaluate(&poly).unwrap(), horner);
    let newton = Table::from_evaluations(points, horner.clone())
        .unwrap()
        .into_coefficients();
    assert_eq!(plan.interpolate(horner).unwrap(), newton);
    assert_eq!(newton, poly);
}

#[test]
fn exhaustive_gf4_inputs_bases_and_shifts() {
    let all = [0, 1, 2, 3].map(|i| Tower2::from_bits(i).unwrap());
    for a in all[1..].iter().copied() {
        for b in all[1..].iter().copied().filter(|&b| b != a) {
            for shift in all {
                for input in 0..256 {
                    let coefficients: [_; 4] =
                        core::array::from_fn(|i| all[(input >> (2 * i)) & 3]);
                    check(&[a, b], shift, &coefficients);
                }
            }
        }
    }
}

#[test]
fn explicit_gf4_vector() {
    let [z, o, x, y] = [0, 1, 2, 3].map(|i| Tower2::from_bits(i).unwrap());
    // On x+1, x, 1, 0 evaluate 1 + x X + (x+1)(X²+X).
    let plan = Plan::new(&[o, x], y).unwrap();
    let mut values = [o, x, y, z];
    plan.forward(&mut values).unwrap();
    assert_eq!(values, [y, o, y, o]);
}

#[test]
fn singleton_and_characteristic_two() {
    for shift in [F2::ZERO, F2::ONE] {
        check(&[], shift, &[F2::ONE]);
        check(&[F2::ONE], shift, &[F2::ONE, F2::ONE]);
    }
    let plan = Plan::new(&[], f(12)).unwrap();
    assert_eq!(plan.evaluate(&Poly::zero()).unwrap(), [F::ZERO]);
    assert_eq!(plan.interpolate(vec![F::ZERO]).unwrap(), Poly::zero());
    let mut row = samples(7);
    plan.forward_batch(&mut row, 7).unwrap();
    assert_eq!(row, samples(7));
}

#[test]
fn arbitrary_directions_against_direct_products_horner_and_newton() {
    let b = [5, 3, 7, 0xb, 0x800000000000001f, 0x45].map(f);
    for m in 0..=b.len() {
        for shift in [F::ZERO, f(3), f(0xf0123456789abcef)] {
            check(&b[..m], shift, &samples(1 << m));
        }
    }
    let t = |x| Tower4::from_bits(x).unwrap();
    check(
        &[t(7), t(13), t(1), t(4)],
        t(6),
        &(0..16).map(t).collect::<Vec<_>>(),
    );
    let u = |x| Tower8::from_bits(x).unwrap();
    check(
        &[u(52), u(81), u(10)],
        u(193),
        &(4..12).map(u).collect::<Vec<_>>(),
    );
}

#[test]
fn cantor_directions_and_isomorphisms() {
    let last64 = Tower64::from_bits(0xb70c3fecc1c7c4cc).unwrap().to_binary();
    let last128 = Tower128::from_bits(0xc1c7c4ccd801fe2b6b65f1fbd173938c)
        .unwrap()
        .to_binary();
    fn verify<B: BinaryField>(plan: Plan<B>, mut last: B) {
        for _ in plan.basis().len()..B::DEGREE {
            last = last.square() + last;
        }
        for &v in plan.basis().iter().rev() {
            assert_eq!(v, last);
            last = last.square() + last;
        }
        assert_eq!(plan.basis()[0], B::ONE);
        let input = span(plan.basis());
        check(plan.basis(), plan.shift(), &input);
    }
    verify(Plan::<F>::cantor(5, f(7)).unwrap(), last64);
    verify(
        Plan::<Binary128>::cantor(5, Binary128::from_bits(75).unwrap()).unwrap(),
        last128,
    );
    assert!(matches!(
        Plan::<F>::cantor(65, F::ZERO),
        Err(Error::DomainTooLarge)
    ));
}

#[test]
fn batches_and_mixed_products_match_independent_transforms() {
    let plan = Plan::<F>::cantor(10, f(0xbadc0ffee)).unwrap();
    let embed = Quadratic128::embed;
    let large_plan = Plan::new(
        &plan.basis().iter().copied().map(embed).collect::<Vec<_>>(),
        embed(plan.shift()),
    )
    .unwrap();
    let input = samples(2 * plan.size());
    let extension = input
        .chunks_exact(2)
        .map(|pair| Quadratic128::new(pair[0], pair[1]))
        .collect::<Vec<_>>();
    let mut expected = extension.clone();
    large_plan.forward(&mut expected).unwrap();
    let mut actual = extension.clone();
    plan.forward_ext(&mut actual).unwrap();
    assert_eq!(actual, expected);
    plan.inverse_ext(&mut actual).unwrap();
    assert_eq!(actual, extension);

    for w in [1, 2, 3, 5, 8, 17] {
        let mut table = samples(plan.size() * w);
        let input = table.clone();
        plan.forward_batch(&mut table, w).unwrap();
        for c in 0..w {
            let mut column = input[c..].iter().step_by(w).copied().collect::<Vec<_>>();
            plan.forward(&mut column).unwrap();
            assert!(column.iter().eq(table[c..].iter().step_by(w)));
        }
        plan.inverse_batch(&mut table, w).unwrap();
        assert_eq!(input, table);
    }
}

#[test]
fn padding_and_systematic_extension_match_interpolation() {
    let plan = Plan::<F>::cantor(8, f(0x55aaff)).unwrap();
    for m in 0..=8 {
        let k = 1 << m;
        let message = samples(k);
        let mut expected = message.clone();
        expected.resize(plan.size(), F::ZERO);
        plan.forward(&mut expected).unwrap();
        let mut actual = vec![F::ONE; plan.size()];
        plan.forward_padded(&message, &mut actual).unwrap();
        assert_eq!(actual, expected);
        let points = (0..k).map(|j| plan.point(j).unwrap()).collect();
        let poly = Table::from_evaluations(points, message.clone())
            .unwrap()
            .into_coefficients();
        plan.extend(&message, &mut actual).unwrap();
        assert_eq!(actual[..k], message);
        for (j, &y) in actual.iter().enumerate() {
            assert_eq!(poly.evaluate(plan.point(j).unwrap()), y);
        }
    }
}

#[test]
fn failures_precede_writes() {
    assert!(matches!(
        Plan::new(&[F::ZERO], F::ZERO),
        Err(Error::DependentDirection(0))
    ));
    assert!(matches!(
        Plan::new(&[f(11), f(14), f(5)], f(10)),
        Err(Error::DependentDirection(2))
    ));
    assert!(matches!(
        Plan::new(&[F2::ONE; 2], F2::ONE),
        Err(Error::DomainTooLarge)
    ));
    assert!(matches!(
        Plan::new(&[F::ONE; usize::BITS as usize - 1], F::ONE),
        Err(Error::DomainTooLarge)
    ));
    let plan = Plan::<F>::cantor(2, F::ZERO).unwrap();
    let mut input = samples(4);
    for k in [0, 3, 5, 8] {
        assert_eq!(
            plan.forward_padded(&samples(k), &mut input),
            Err(Error::InvalidPrefix)
        );
        assert_eq!(
            plan.extend(&samples(k), &mut input),
            Err(Error::InvalidPrefix)
        );
    }
    assert_eq!(plan.forward_batch(&mut input, 0), Err(Error::ZeroWidth));
    // The element count fits in usize, but the byte count exceeds isize::MAX.
    let width = isize::MAX as usize / size_of::<F>() / plan.size() + 1;
    assert_eq!(
        plan.forward_batch(&mut input, width),
        Err(Error::DomainTooLarge)
    );
    assert_eq!(
        plan.inverse_batch(&mut input, usize::MAX),
        Err(Error::DomainTooLarge)
    );
    assert_eq!(
        plan.evaluate(&Poly::from_coefficients(samples(5))),
        Err(Error::DegreeTooHigh)
    );
    for len in [0, 1, 3] {
        let values = &mut input[..len];
        let error = Err(Error::LengthMismatch {
            expected: 4,
            actual: len,
        });
        assert_eq!(plan.forward(values), error);
        assert_eq!(plan.inverse(values), error);
        assert_eq!(plan.monomial_to_novel(values), error);
        assert_eq!(plan.novel_to_monomial(values), error);
        assert_eq!(plan.extend(&[F::ONE], values), error);
        assert_eq!(plan.forward_padded(&[F::ONE], values), error);
    }
    assert_eq!(input, samples(4));
}

// A conventional stage-by-stage oracle. Build each row by enumerating all
// subset sums of the higher direction images. Independent of compact deltas.
fn staged(plan: &Plan<F>, values: &mut [F]) {
    let mut images = plan.basis().to_vec();
    let mut origin = plan.shift();
    let mut rows = Vec::new();
    for i in 0..images.len() {
        let d = images[i];
        let inv = d.try_inverse().unwrap();
        let row: Vec<_> = span(&images[i + 1..])
            .into_iter()
            .map(|x| (x + origin) * inv)
            .collect();
        rows.push(row);
        origin = origin.square() + origin * d;
        for v in &mut images[i + 1..] {
            *v = v.square() + *v * d;
        }
    }
    for (i, row) in rows.iter().enumerate().rev() {
        let h = 1 << i;
        for (block, &t) in values.chunks_exact_mut(2 * h).zip(row) {
            for j in 0..h {
                let (a, b) = (block[j], block[h + j]);
                block[j] = a + t * b;
                block[h + j] = a + (t + F::ONE) * b;
            }
        }
    }
}

#[test]
fn fused_layers_and_conversion_match_independent_values() {
    for m in 0..=17 {
        let basis = (0..m)
            .map(|i| f(1u64 << (i + 2)) + f(3))
            .collect::<Vec<_>>();
        let shift = f(0xf00243500092);
        for plan in [
            Plan::<F>::cantor(m, shift).unwrap(),
            Plan::new(&basis, shift).unwrap(),
        ] {
            let input = samples(1 << m);
            let mut expected = input.clone();
            staged(&plan, &mut expected);
            let mut actual = input.clone();
            plan.forward(&mut actual).unwrap();
            assert_eq!(actual, expected);
            plan.inverse(&mut expected).unwrap();
            assert_eq!(input, expected);

            let poly = Poly::from_coefficients(input);
            let output = plan.evaluate(&poly).unwrap();
            for j in [0, plan.size() / 3, plan.size() / 2, plan.size() - 1] {
                assert_eq!(
                    output[j],
                    poly.evaluate(plan.point(j).unwrap()),
                    "m={m}, point={j}"
                );
            }
            assert_eq!(plan.interpolate(output).unwrap(), poly);
        }
    }
}

#[test]
fn parity_and_batch_offsets_cross_tiles() {
    let plan = Plan::<F>::cantor(16, f(17)).unwrap();
    let input = samples(plan.size());
    for depth in [0, 1, 2, 3, 4, 8, 11, 12, 13, 14, 15, 16] {
        let k = 1 << depth;
        let mut output = vec![F::ZERO; plan.size()];
        plan.extend(&input[..k], &mut output).unwrap();
        assert_eq!(output[..k], input[..k]);
        plan.inverse(&mut output).unwrap();
        assert!(output[k..].iter().all(Field::is_zero));
        let mut values = input.clone();
        plan.forward_padded(&input[..k], &mut values).unwrap();
        plan.inverse(&mut values).unwrap();
        assert_eq!(values[..k], input[..k]);
        assert!(values[k..].iter().all(Field::is_zero));
    }
    let mut batch = samples(plan.size() * 3);
    let mut column = batch[2..].iter().step_by(3).copied().collect::<Vec<_>>();
    staged(&plan, &mut column);
    plan.forward_batch(&mut batch, 3).unwrap();
    assert!(column.iter().eq(batch[2..].iter().step_by(3)));
}

#[cfg(feature = "parallel")]
#[test]
fn parallel_matches_serial_across_worker_counts() {
    for threads in [1, 2, 3, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| {
            for m in [0, 5, 12, 13, 14, 15, 16, 17] {
                let plan = Plan::<F>::cantor(m, f(0xbadc0ffee)).unwrap();
                let mut values = samples(plan.size());
                let input = values.clone();
                let mut oracle = input.clone();
                plan.forward(&mut oracle).unwrap();
                plan.forward_parallel(&mut values).unwrap();
                assert_eq!(values, oracle);
                plan.inverse_parallel(&mut oracle).unwrap();
                assert_eq!(input, oracle);
                assert!(plan.forward_parallel(&mut oracle[1..]).is_err());
                assert_eq!(input, oracle);
            }
        });
    }
}

#[test]
fn tower_domains_commute_with_the_fixed_isomorphisms() {
    macro_rules! verify {
        ($binary:ty,$tower:ty) => {{
            let b = |v| <$binary>::from_bits(v).unwrap();
            let shift = b(0xa432).to_tower();
            let basis = [4, 7, 9, 16].map(|v| b(v).to_tower());
            let plan = Plan::new(&basis.map(<$tower>::to_binary), shift.to_binary()).unwrap();
            let oracle = Plan::new(&basis, shift).unwrap();
            let input: Vec<_> = (0..16).map(|i| b(i * 9917).to_tower()).collect();
            let mut work = vec![<$binary>::ZERO; 16];
            let mut actual = input.clone();
            assert!(plan.forward_tower(&mut actual, &mut work[1..]).is_err());
            assert!(plan.inverse_tower(&mut actual[..7], &mut work).is_err());
            assert_eq!(input, actual);
            assert!(work.iter().all(Field::is_zero));
            let mut expected = input.clone();
            oracle.forward(&mut expected).unwrap();
            let mut public = input.clone();
            assert!(
                plan.forward_tower_public(&mut public, &mut work[..15])
                    .is_err()
            );
            assert_eq!(public, input);
            plan.forward_tower_public(&mut public, &mut work).unwrap();
            assert_eq!(expected, public);
            plan.inverse_tower_public(&mut public, &mut work).unwrap();
            assert_eq!(input, public);
            plan.forward_tower(&mut actual, &mut work).unwrap();
            assert_eq!(expected, actual);
            for (j, &v) in expected.iter().enumerate() {
                assert_eq!(plan.point(j).unwrap().to_tower(), oracle.point(j).unwrap());
                assert_eq!(work[j], v.to_binary());
            }
            plan.inverse_tower(&mut expected, &mut work).unwrap();
            assert_eq!(input, expected);
        }};
    }
    verify!(F, Tower64);
    verify!(Binary128, Tower128);
}

#[test]
fn zero_twiddle_shortcuts_and_translated_zero_blocks() {
    for log in 2..=13 {
        let domain = Plan::<F>::cantor(log, F::ZERO).unwrap();
        for j in [0, 1, (1 << log) - 2, 1 << (log - 1)] {
            let plan = Plan::new(domain.basis(), domain.point(j).unwrap()).unwrap();
            let mut original = samples(1 << log);
            let mut expected = original.clone();
            staged(&plan, &mut expected);
            plan.forward(&mut original).unwrap();
            assert_eq!(expected, original);
            plan.inverse(&mut expected).unwrap();
            assert_eq!(expected, samples(1 << log));
        }
    }
}

#[test]
fn batches_wider_than_a_tile() {
    let plan = Plan::<F>::cantor(3, f(51)).unwrap();
    let width = 4097;
    let input = samples(plan.size() * width);
    let mut batch = input.clone();
    plan.forward_batch(&mut batch, width).unwrap();
    for c in [0, 1, 4095, 4096] {
        let mut column = input[c..]
            .iter()
            .step_by(width)
            .copied()
            .collect::<Vec<_>>();
        plan.forward(&mut column).unwrap();
        assert!(column.iter().eq(batch[c..].iter().step_by(width)));
    }
    plan.inverse_batch(&mut batch, width).unwrap();
    assert_eq!(batch, input);
}
