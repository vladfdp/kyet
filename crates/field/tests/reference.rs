use kyet_field::{
    Binary64, Binary128, BinaryField, ExtensionField, F2, Field, Quadratic128, QuadraticExtension,
    Tower2 as F4, Tower4, Tower8, Tower16, Tower32, Tower64, Tower128,
};

#[test]
fn prime_field_operators_agree_with_the_boolean_model() {
    for a in [false, true] {
        let value = F2::from(a);
        assert_eq!(bool::from(value), a);
        assert_eq!(value / F2::ONE, value);
        assert_eq!(value.try_inverse(), a.then_some(F2::ONE));
        assert_eq!(-value, value);
        assert_eq!(value.sqrt(), value);
        for b in [false, true] {
            assert_eq!(F2::from(a ^ b), value + F2::from(b));
            assert_eq!(F2::from(a ^ b), value - F2::from(b));
            assert_eq!(F2::from(a & b), value * F2::from(b));
        }
    }
}

#[test]
#[should_panic(expected = "division by zero")]
fn division_by_zero_panics() {
    let _ = F2::ONE / F2::ZERO;
}

#[test]
fn quadratic_reference_agrees_with_the_four_element_field() {
    let zero = F4::ZERO;
    let one = F4::ONE;
    let x = F4::new(F2::ZERO, F2::ONE);
    let x_plus_one = F4::new(F2::ONE, F2::ONE);
    let elements = [zero, one, x, x_plus_one];
    // The nonzero elements are 1, x, and x² = x + 1, with x³ = 1.
    let products = [
        [zero; 4],
        elements,
        [zero, x, x_plus_one, one],
        [zero, x_plus_one, one, x],
    ];
    let inverses = [None, Some(one), Some(x_plus_one), Some(x)];

    assert_eq!(F4::DEGREE, 2);
    assert_eq!(F4::RELATIVE_DEGREE, 2);
    assert_eq!(zero.pow(0), one);
    assert_eq!(x.pow(3), one);
    assert_eq!(x.conjugate(), x_plus_one);
    assert_eq!(x.norm(), F2::ONE);
    assert_eq!(x.trace(), F2::ONE);
    assert_eq!(one.trace(), F2::ZERO);

    for (i, &a) in elements.iter().enumerate() {
        for (j, &b) in elements.iter().enumerate() {
            assert_eq!(a + b, elements[i ^ j], "sum at ({i}, {j})");
            assert_eq!(a * b, products[i][j], "product at ({i}, {j})");
        }

        assert_eq!(a.try_inverse(), inverses[i]);
        assert_eq!(a.square(), products[i][i]);
        assert_eq!(a.sqrt().square(), a);
        assert_eq!(a.frobenius(3), a.square());
        assert_eq!(a.conjugate().conjugate(), a);
        assert_eq!(a.add_base(F2::ONE), elements[i ^ 1]);
        assert_eq!(a.mul_base(F2::ZERO), zero);
        assert_eq!(a.mul_base(F2::ONE), a);

        let constant = F2::from(i & 1 != 0);
        let linear = F2::from(i & 2 != 0);
        assert_eq!(F4::from_components(constant, linear), a);
        assert_eq!(a.components(), (constant, linear));
        assert_eq!(F4::from_coordinates(&[constant, linear]), Some(a));
        let mut coordinates = [F2::ZERO; 2];
        assert_eq!(a.write_coordinates(&mut coordinates), Some(()));
        assert_eq!(coordinates, [constant, linear]);
    }
    assert_eq!(F4::from_coordinates(&[F2::ONE]), None);
    let mut invalid_output = [F2::ONE; 3];
    assert_eq!(x.write_coordinates(&mut invalid_output), None);
    assert_eq!(invalid_output, [F2::ONE; 3]);
}

#[test]
fn packed_coordinates_treat_word_width_as_storage() {
    let all64 = Binary64::from_bits(u64::MAX).unwrap();
    assert_eq!(all64.to_bits(), u64::MAX);
    let zero64 = Binary64::from_bits(0).unwrap();
    assert_eq!(
        Quadratic128::new(zero64, all64).into_components(),
        (zero64, all64)
    );

    let all128 = Binary128::from_bits(u128::MAX).unwrap();
    assert_eq!(all128.to_bits(), u128::MAX);
}

#[test]
fn tower_storage_matches_the_backing_word() {
    fn check<T, Word>() {
        assert_eq!(size_of::<T>(), size_of::<Word>());
        assert_eq!(align_of::<T>(), align_of::<Word>());
    }

    check::<F4, u8>();
    check::<Tower4, u8>();
    check::<Tower8, u8>();
    check::<Tower16, u16>();
    check::<Tower32, u32>();
    check::<Tower64, u64>();
    check::<Tower128, u128>();
}

#[test]
fn tower_words_split_low_coordinate_first() {
    for bits in 0..=u8::MAX {
        assert_eq!(
            F4::from_bits(bits).map(F4::to_bits),
            (bits < 4).then_some(bits)
        );
        assert_eq!(
            Tower4::from_bits(bits).map(Tower4::to_bits),
            (bits < 16).then_some(bits)
        );
    }

    // Follow every individual coefficient all the way down to the F2 leaves.
    for bit in 0..128 {
        let word = 1u128 << bit;
        let value = Tower128::from_bits(word).unwrap();
        assert_eq!(value.to_bits(), word);
        macro_rules! descend {
            ($value:expr, $field:ty, $half:literal) => {{
                let (lo, hi) = $value.into_components();
                assert_eq!(<$field>::new(lo, hi), $value);
                assert_eq!(
                    u128::from(<$field>::embed(lo).to_bits()),
                    u128::from(lo.to_bits())
                );
                if bit & $half == 0 {
                    assert!(hi.is_zero());
                    lo
                } else {
                    assert!(lo.is_zero());
                    hi
                }
            }};
        }
        let v64 = descend!(value, Tower128, 64);
        let v32 = descend!(v64, Tower64, 32);
        let v16 = descend!(v32, Tower32, 16);
        let v8 = descend!(v16, Tower16, 8);
        let v4 = descend!(v8, Tower8, 4);
        let v2 = descend!(v4, Tower4, 2);
        assert_eq!(
            v2.into_components(),
            (F2::from(bit & 1 == 0), F2::from(bit & 1 != 0))
        );
    }
}

#[test]
fn tower8_matches_schoolbook_multiplication() {
    let z2 = Tower4::new(F4::ZERO, F4::ONE);
    for i in 0..=u8::MAX {
        let a = Tower8::from_bits(i).unwrap();
        let (a0, a1) = a.into_components();
        assert_eq!((a0.to_bits(), a1.to_bits()), (i & 15, i >> 4));
        assert_eq!(
            a.try_inverse().map(|inv| a * inv),
            (i != 0).then_some(Tower8::ONE)
        );
        for j in 0..=u8::MAX {
            let b = Tower8::from_bits(j).unwrap();
            let (b0, b1) = b.into_components();
            let hi = a1 * b1;
            let product = Tower8::new(a0 * b0 + hi, a0 * b1 + a1 * b0 + hi * z2);
            assert_eq!(a * b, product);
            assert_eq!((a + b).to_bits(), i ^ j);
        }
    }
}

#[test]
fn tower_products_match_independent_polynomial_basis_vectors() {
    // Computed by mapping the tower monomials to the binary polynomial
    // basis, multiplying with long division and applying the inverse map.
    let a = Tower128::from_bits(0xb234_5678_9abc_def0_ffee_ddcc_bbaa_9988).unwrap();
    let b = Tower128::from_bits(0xfedc_ba98_7654_3210_8877_6655_4433_2211).unwrap();
    let (a0, a1) = a.into_components();
    let b0 = b.into_components().0;
    assert_eq!((a0 * b0).to_bits(), 0xe880_4873_155b_d990);
    assert_eq!((a * b).to_bits(), 0x59b4_8da4_2de9_4e1c_a379_5d4e_1253_d52f);
    assert_eq!(a.mul_base(b0), Tower128::new(a0 * b0, a1 * b0));
    assert_eq!(a.mul_base(b0), a * Tower128::embed(b0));
    assert_eq!((a * b) / b, a);
}

#[test]
fn binary_fields_match_polynomial_reduction_vectors() {
    let b64 = |bits| Binary64::from_bits(bits).unwrap();
    let b128 = |bits| Binary128::from_bits(bits).unwrap();

    assert_eq!(b64(1 << 63) * b64(2), b64(0x1b));
    assert_eq!(b128(1 << 127) * b128(2), b128(0x87));

    // The highest possible product degree forces the second reduction fold.
    assert_eq!(b64(1 << 63).square(), b64(0xc000_0000_0000_005a));
    assert_eq!(
        b128(1 << 127).square(),
        b128(0xc000_0000_0000_0000_0000_0000_0000_1067),
    );

    // The full-width vectors were computed by forming the full binary
    // polynomial product and then reducing it by polynomial long division.
    let a64 = b64(0xffee_ddcc_bbaa_9988);
    let rhs64 = b64(0x8877_6655_4433_2211);
    let product64 = b64(0x9b28_4890_9003_63d4);
    assert_eq!(a64 * rhs64, product64);
    assert_eq!(a64.square(), b64(0x4545_5f5f_2d2d_3771));
    assert_eq!(product64 / rhs64, a64);
    assert_eq!(Binary64::ZERO.try_inverse(), None);

    let a128 = b128(0xb234_5678_9abc_def0_ffee_ddcc_bbaa_9988);
    let rhs128 = b128(0xfedc_ba98_7654_3210_8877_6655_4433_2211);
    let product128 = b128(0x7d9b_f159_f462_0a8b_dbf0_bf17_1cac_faef);
    assert_eq!(a128 * rhs128, product128);
    assert_eq!(
        a128.square(),
        b128(0x0c4b_c72c_ac37_9ab1_21ba_36dd_5dc6_7a29)
    );
    assert_eq!(product128 / rhs128, a128);
    assert_eq!(Binary128::ZERO.try_inverse(), None);

    // For either modulus f, X * ((f + 1) / X) reduces to one.
    assert_eq!(b64(2).try_inverse(), Some(b64((1 << 63) | 0x0d)));
    assert_eq!(b128(2).try_inverse(), Some(b128((1 << 127) | 0x43)));
    assert_eq!(a64.try_inverse(), Some(a64.pow(u128::from(u64::MAX) - 1)));
    assert_eq!(a128.try_inverse(), Some(a128.pow(u128::MAX - 1)));
}

#[test]
fn quadratic128_matches_leanvm_polynomial() {
    let b64 = |bits| Binary64::from_bits(bits).unwrap();
    let x = b64(2);
    let y = Quadratic128::new(Binary64::ZERO, Binary64::ONE);
    assert_eq!(y.square(), Quadratic128::new(Binary64::ONE, x));
    // Equal coordinates cancel in the constant term. The leading bit of
    // (x^63)^2 forces another reduction when multiplied by x.
    let high = b64(1 << 63);
    assert_eq!(
        Quadratic128::new(high, high).square(),
        Quadratic128::new(Binary64::ZERO, b64(0x8000_0000_0000_00af))
    );
    assert_eq!(y.conjugate(), Quadratic128::new(x, Binary64::ONE));
    assert_eq!(y.norm(), Binary64::ONE);
    assert_eq!(y.trace(), x);

    let a = Quadratic128::new(b64(0xb234_5678_9abc_def0), b64(0xffee_ddcc_bbaa_9988));
    let rhs = Quadratic128::new(b64(0xfedc_ba98_7654_3210), b64(0x8877_6655_4433_2211));
    let product = Quadratic128::new(b64(0xbc23_4cee_e659_36e1), b64(0xa2fb_13b2_653b_d3b2));
    assert_eq!(a * rhs, product);
    assert_eq!(a.square(), a * a);
    assert_eq!(product / rhs, a);
    assert_eq!(
        Quadratic128::embed(x).into_components(),
        (x, Binary64::ZERO)
    );
    assert_eq!(a.mul_base(x), a * Quadratic128::embed(x));
    assert_eq!(a * a.conjugate(), Quadratic128::embed(a.norm()));
    assert_eq!(Quadratic128::ZERO.try_inverse(), None);
}

fn tower_generator<Base: Field, Ext: QuadraticExtension<Base>>(previous: Base) -> Ext {
    let generator = Ext::from_components(Base::ZERO, Base::ONE);
    assert_eq!(
        generator.square(),
        Ext::from_components(Base::ONE, previous)
    );
    assert_eq!(generator * generator.conjugate(), Ext::ONE);
    assert_eq!(Ext::ZERO.try_inverse(), None);
    assert_eq!(generator.try_inverse(), Some(generator.conjugate()));
    let a = generator + Ext::ONE;
    assert_eq!(a * a.try_inverse().unwrap(), Ext::ONE);
    generator
}

#[test]
fn tower_layers_match_the_comppoly_recurrence() {
    let layer2: F4 = tower_generator(F2::ONE);
    let layer4: Tower4 = tower_generator(layer2);
    let layer8: Tower8 = tower_generator(layer4);
    let layer16: Tower16 = tower_generator(layer8);
    let layer32: Tower32 = tower_generator(layer16);
    let layer64: Tower64 = tower_generator(layer32);
    let _: Tower128 = tower_generator(layer64);

    let tower = Tower128::new(layer64, layer64);
    assert_eq!(Tower128::DEGREE, 128);
    assert_eq!(tower.into_components(), (layer64, layer64));
    assert_eq!(tower * tower.try_inverse().unwrap(), Tower128::ONE);
    assert_eq!(Tower128::ZERO.try_inverse(), None);
}

#[test]
fn binary128_fixed_factor_products_match_bitwise_reduction() {
    // Shift one monomial at a time, independently of both product reducers.
    fn bitwise(mut x: u128, mut y: u128) -> u128 {
        let mut result = 0;
        while y != 0 {
            if y & 1 != 0 {
                result ^= x;
            }
            let carry = x >> 127;
            x <<= 1;
            if carry != 0 {
                x ^= 0x87;
            }
            y >>= 1;
        }
        result
    }
    let inputs = || {
        (0..128).map(|i| 1u128 << i).chain([
            0,
            u128::MAX,
            0x829e_0060_559e_ed39_50fe_1898_7d2a_b53d,
        ])
    };
    for x in inputs() {
        for y in inputs() {
            let a = Binary128::from_bits(x).unwrap();
            let b = Binary128::from_bits(y).unwrap();
            assert_eq!(a.mul_by_constant(b).to_bits(), bitwise(x, y));
        }
    }
}

#[test]
fn cantor_chains_end_at_the_chosen_tower_images() {
    fn check<F: BinaryField>(basis: &[F], last: F) {
        assert_eq!(basis.len(), F::DEGREE);
        assert_eq!(basis[0], F::ONE);
        assert_eq!(basis[F::DEGREE - 1], last);
        for pair in basis.windows(2) {
            assert_eq!(pair[0], pair[1].square() + pair[1]);
        }
    }
    check(
        &Binary64::CANTOR_BASIS,
        Tower64::from_bits(0xb70c3fecc1c7c4cc).unwrap().to_binary(),
    );
    check(
        &Binary128::CANTOR_BASIS,
        Tower128::from_bits(0xc1c7c4ccd801fe2b6b65f1fbd173938c)
            .unwrap()
            .to_binary(),
    );
}

#[test]
fn binary64_paired_products_match_bitwise_reduction() {
    fn bitwise(mut x: u64, mut y: u64) -> u64 {
        let mut result = 0;
        while y != 0 {
            if y & 1 != 0 {
                result ^= x;
            }
            let carry = x >> 63;
            x <<= 1;
            if carry != 0 {
                x ^= 0x1b;
            }
            y >>= 1;
        }
        result
    }
    let inputs = || {
        (0..64)
            .map(|i| 1u64 << i)
            .chain([0, u64::MAX, 0x33a0_712c_3c92_ef59])
    };
    for x in inputs() {
        for y in inputs() {
            let pair = [x, x.rotate_left(21) ^ 0x5ca7_b6dd_8ed3_d230];
            let got = Binary64::mul_pair(
                pair.map(|v| Binary64::from_bits(v).unwrap()),
                Binary64::from_bits(y).unwrap(),
            );
            assert_eq!(got.map(Binary64::to_bits), pair.map(|v| bitwise(v, y)));
        }
    }
}
