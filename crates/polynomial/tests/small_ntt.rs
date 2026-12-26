use kyet_field::{Field, Tower8, Tower16};
use kyet_polynomial::{AdditiveNtt, AdditiveNttError};

#[test]
fn arbitrary_widths_and_affine_directions() {
    let basis = [5, 3, 7, 0xb, 0x1f, 0x45].map(|i| Tower8::from_bits(i).unwrap());
    for m in 0..=basis.len() {
        let plan = AdditiveNtt::new(&basis[..m], Tower8::from_bits(201).unwrap()).unwrap();
        let prepared = plan.prepare_batch();
        for width in [1, 3, 8, 15, 16, 17, 31, 32, 33, 64] {
            let mut actual = (0..width * plan.size())
                .map(|i| Tower8::from_bits((i * 73 + 19) as u8).unwrap())
                .collect::<Vec<_>>();
            let input = actual.clone();
            prepared.forward_batch(&mut actual, width).unwrap();
            for c in 0..width {
                let mut column = input[c..]
                    .iter()
                    .step_by(width)
                    .copied()
                    .collect::<Vec<_>>();
                plan.forward(&mut column).unwrap();
                assert!(column.iter().eq(actual[c..].iter().step_by(width)));
            }
            prepared.inverse_batch(&mut actual, width).unwrap();
            assert_eq!(actual, input);
        }
    }
}

#[test]
fn quadratic_batches_match_scalar_plan() {
    let basis = (0..10)
        .map(|i| Tower16::from_bits(1 << i).unwrap())
        .collect::<Vec<_>>();
    for shift in [Tower16::ZERO, Tower16::from_bits(0xa6c7).unwrap()] {
        let plan = AdditiveNtt::new(&basis, shift).unwrap();
        let prepared = plan.prepare_batch();
        for width in [1, 16, 19] {
            let mut input = (0..width * plan.size())
                .map(|i| Tower16::from_bits((i * 27989 + 21) as u16).unwrap())
                .collect::<Vec<_>>();
            let mut expected = input.clone();
            let mut actual = input.clone();
            plan.forward_batch(&mut expected, width).unwrap();
            prepared.forward_batch(&mut actual, width).unwrap();
            assert_eq!(actual, expected);
            prepared.inverse_batch(&mut actual, width).unwrap();
            assert_eq!(actual, input);
            prepared.inverse_batch(&mut actual, width).unwrap();
            plan.inverse_batch(&mut input, width).unwrap();
            assert_eq!(actual, input);
        }
    }
}

#[test]
fn invalid_batches_keep_their_contents() {
    let plan = AdditiveNtt::new(&[Tower16::ONE], Tower16::ZERO).unwrap();
    let prepared = plan.prepare_batch();
    let mut data = [Tower16::ONE; 32];
    for width in [0, 1, usize::MAX] {
        let err = match width {
            0 => AdditiveNttError::ZeroWidth,
            1 => AdditiveNttError::LengthMismatch {
                expected: 2,
                actual: 32,
            },
            _ => AdditiveNttError::DomainTooLarge,
        };
        assert_eq!(prepared.forward_batch(&mut data, width), Err(err));
        assert_eq!(prepared.inverse_batch(&mut data, width), Err(err));
        assert_eq!(data, [Tower16::ONE; 32]);
    }
}

#[test]
fn full_tower8_domain_preserves_interleaved_linear_polynomials() {
    const WIDTH: usize = 16;
    const SHIFT: u8 = 0xd6;
    let basis: [_; 8] = core::array::from_fn(|i| Tower8::from_bits(1 << i).unwrap());
    let plan = AdditiveNtt::new(&basis, Tower8::from_bits(SHIFT).unwrap()).unwrap();
    let prepared = plan.prepare_batch();
    let mut values = vec![Tower8::ZERO; 256 * WIDTH];
    // The first normalized factor is X. Use different constants and alternate
    // slopes so the result checks both the point order and the batch lanes.
    for (c, a) in values[..WIDTH].iter_mut().enumerate() {
        *a = Tower8::from_bits(17 * c as u8).unwrap();
    }
    for a in values[WIDTH..2 * WIDTH].iter_mut().step_by(2) {
        *a = Tower8::ONE;
    }
    let input = values.clone();
    prepared.forward_batch(&mut values, WIDTH).unwrap();
    for (j, row) in values.chunks_exact(WIDTH).enumerate() {
        for (c, value) in row.iter().enumerate() {
            let linear = if c.is_multiple_of(2) {
                SHIFT ^ j as u8
            } else {
                0
            };
            assert_eq!(value.to_bits(), linear ^ (17 * c as u8));
        }
    }
    prepared.inverse_batch(&mut values, WIDTH).unwrap();
    assert_eq!(values, input);
}

#[test]
fn full_tower16_domain_separates_the_two_top_cosets() {
    const SHIFT: u16 = 0xa6c7;
    const HIGH: u16 = 0x6513;
    let basis: [_; 16] = core::array::from_fn(|i| Tower16::from_bits(1 << i).unwrap());
    let plan = AdditiveNtt::new(&basis, Tower16::from_bits(SHIFT).unwrap()).unwrap();
    let prepared = plan.prepare_batch();
    let mut values = vec![Tower16::ZERO; 1 << 16];
    values[1] = Tower16::ONE;
    values[1 << 15] = Tower16::from_bits(HIGH).unwrap();
    let input = values.clone();
    prepared.forward_batch(&mut values, 1).unwrap();
    // w_15 vanishes on the low 15-bit span and is one on its other coset.
    // Thus X + HIGH*w_15(X) can be checked using just the point's raw bits.
    for (j, value) in values.iter().enumerate() {
        let point = SHIFT ^ j as u16;
        let expected = if point >> 15 == 0 {
            point
        } else {
            point ^ HIGH
        };
        assert_eq!(value.to_bits(), expected, "index {j}");
    }
    prepared.inverse_batch(&mut values, 1).unwrap();
    assert_eq!(values, input);
}
