use kyet_field::{
    Binary64, BinaryField, Direct128, ExtensionField, F2, Field, Quadratic128, QuadraticExtension,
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

    let all128 = Direct128::from_bits(u128::MAX).unwrap();
    assert_eq!(all128.to_bits(), u128::MAX);
}

#[test]
fn direct_fields_match_polynomial_reduction_vectors() {
    let b64 = |bits| Binary64::from_bits(bits).unwrap();
    let d128 = |bits| Direct128::from_bits(bits).unwrap();

    assert_eq!(b64(1 << 63) * b64(2), b64(0x1b));
    assert_eq!(d128(1 << 127) * d128(2), d128(0x87));

    // The highest possible product degree forces the second reduction fold.
    assert_eq!(b64(1 << 63).square(), b64(0xc000_0000_0000_005a));
    assert_eq!(
        d128(1 << 127).square(),
        d128(0xc000_0000_0000_0000_0000_0000_0000_1067),
    );

    // The full-width vectors were computed by forming the full binary
    // polynomial product and then reducing it by polynomial long division.
    let a64 = b64(0xffee_ddcc_bbaa_9988);
    let rhs64 = b64(0x8877_6655_4433_2211);
    let product64 = b64(0x9b28_4890_9003_63d4);
    assert_eq!(a64 * rhs64, product64);
    assert_eq!(product64 / rhs64, a64);
    assert_eq!(Binary64::ZERO.try_inverse(), None);

    let a128 = d128(0xb234_5678_9abc_def0_ffee_ddcc_bbaa_9988);
    let rhs128 = d128(0xfedc_ba98_7654_3210_8877_6655_4433_2211);
    let product128 = d128(0x7d9b_f159_f462_0a8b_dbf0_bf17_1cac_faef);
    assert_eq!(a128 * rhs128, product128);
    assert_eq!(product128 / rhs128, a128);
    assert_eq!(Direct128::ZERO.try_inverse(), None);
}

#[test]
fn quadratic128_matches_leanvm_polynomial() {
    let b64 = |bits| Binary64::from_bits(bits).unwrap();
    let x = b64(2);
    let y = Quadratic128::new(Binary64::ZERO, Binary64::ONE);
    assert_eq!(y.square(), Quadratic128::new(Binary64::ONE, x));
    assert_eq!(y.conjugate(), Quadratic128::new(x, Binary64::ONE));
    assert_eq!(y.norm(), Binary64::ONE);
    assert_eq!(y.trace(), x);

    let a = Quadratic128::new(b64(0xb234_5678_9abc_def0), b64(0xffee_ddcc_bbaa_9988));
    let rhs = Quadratic128::new(b64(0xfedc_ba98_7654_3210), b64(0x8877_6655_4433_2211));
    let product = Quadratic128::new(b64(0xbc23_4cee_e659_36e1), b64(0xa2fb_13b2_653b_d3b2));
    assert_eq!(a * rhs, product);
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
