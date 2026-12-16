use kyet_field::{
    Binary64, BinaryField, Direct128, ExtensionField, Field, Quadratic128, QuadraticExtension,
    Tower64, Tower128,
};

fn binary(word: u128) -> Binary64 {
    Binary64::from_bits(word as u64).unwrap()
}

fn tower64(word: u128) -> Tower64 {
    Tower64::from_bits(word as u64).unwrap()
}

fn direct(word: u128) -> Direct128 {
    Direct128::from_bits(word).unwrap()
}

fn quadratic(word: u128) -> Quadratic128 {
    Quadratic128::new(binary(word), binary(word >> 64))
}

fn tower128(word: u128) -> Tower128 {
    Tower128::from_bits(word).unwrap()
}

#[test]
fn generator_images_fix_the_choice_of_isomorphism() {
    // Independent fixtures from polynomial long division and binary elimination
    // using the Plonky3 tower roots and the smaller of the two A coordinates.
    assert_eq!(binary(2).to_tower(), tower64(0x4d12_d23e_481d_71dd));
    assert_eq!(tower64(1 << 32).to_binary(), binary(0x3f2a_7c50_1e89_8bcd));
    let d = direct(2);
    let z = Tower128::new(Tower64::ZERO, Tower64::ONE);
    let y = Quadratic128::new(Binary64::ZERO, Binary64::ONE);
    assert_eq!(
        d.to_tower(),
        tower128(0x041a_3204_6745_3323_035b_fc62_63b8_87c5)
    );
    assert_eq!(
        d.to_quadratic(),
        quadratic(0x8e5d_706d_0efe_dccd_646e_9c9e_084c_55e8)
    );
    assert_eq!(
        z.to_direct(),
        direct(0x9cfc_a256_33f9_993f_4e1f_5110_70b2_3e78)
    );
    assert_eq!(
        z.to_quadratic(),
        quadratic(0x9f95_3e28_0f44_c5eb_e6c4_b326_0c9e_9f5f)
    );
    assert_eq!(
        y.to_direct(),
        direct(0x7d9b_b4d6_0d9b_e046_a1b7_ce1a_d672_c14b)
    );
    assert_eq!(
        y.to_tower(),
        tower128(0x481d_71dd_3587_9a23_ea7f_d2ef_db1c_f64c)
    );
}

const SAMPLE: u128 = 0xfedc_ba98_7654_3210_0123_4567_89ab_cdef;

fn check_map<S: BinaryField, T: BinaryField>(
    element: fn(u128) -> S,
    map: fn(S) -> T,
    public: fn(S) -> T,
    reverse: fn(T) -> S,
) {
    assert_eq!(map(S::ZERO), T::ZERO);
    assert_eq!(map(S::ONE), T::ONE);
    assert_eq!(map(S::ZERO).try_inverse(), None);

    // Exercise every entry of every public lookup table in isolation.
    for shift in (0..S::DEGREE).step_by(8) {
        for byte in 0..=255 {
            let a = element(byte << shift);
            assert_eq!(public(a), map(a), "byte {byte} at offset {shift}");
        }
    }

    for i in 0..S::DEGREE {
        let a = element(1 << i);
        assert_eq!(reverse(map(a)), a);
    }
    for i in 0..16 {
        let a = element(SAMPLE.rotate_left(i * 7));
        let b = element(!SAMPLE.rotate_right(i * 3));
        assert_eq!(reverse(map(a)), a);
        assert_eq!(public(a), map(a));
        assert_eq!(map(a + b), map(a) + map(b));
        assert_eq!(map(a - b), map(a) - map(b));
        assert_eq!(map(a * b), map(a) * map(b));
        assert_eq!(map(a / b), map(a) / map(b));
        assert_eq!(map(a.square()), map(a).square());
        assert_eq!(a.try_inverse().map(map), map(a).try_inverse());
    }
}

#[test]
fn all_directions_preserve_operations_and_agree_with_public_lookups() {
    check_map(
        binary,
        Binary64::to_tower,
        Binary64::to_tower_public,
        Tower64::to_binary,
    );
    check_map(
        tower64,
        Tower64::to_binary,
        Tower64::to_binary_public,
        Binary64::to_tower,
    );
    check_map(
        direct,
        Direct128::to_tower,
        Direct128::to_tower_public,
        Tower128::to_direct,
    );
    check_map(
        tower128,
        Tower128::to_direct,
        Tower128::to_direct_public,
        Direct128::to_tower,
    );
    check_map(
        direct,
        Direct128::to_quadratic,
        Direct128::to_quadratic_public,
        Quadratic128::to_direct,
    );
    check_map(
        quadratic,
        Quadratic128::to_direct,
        Quadratic128::to_direct_public,
        Direct128::to_quadratic,
    );
    check_map(
        quadratic,
        Quadratic128::to_tower,
        Quadratic128::to_tower_public,
        Tower128::to_quadratic,
    );
    check_map(
        tower128,
        Tower128::to_quadratic,
        Tower128::to_quadratic_public,
        Quadratic128::to_tower,
    );
}

#[test]
fn maps_preserve_products_of_all_ordered_basis_pairs() {
    // Bilinearity extends these identities to the entire field. One direction
    // per pair suffices because both inverse orders are checked on each basis.
    fn check<S: BinaryField, T: Field>(element: fn(u128) -> S, map: fn(S) -> T) {
        for i in 0..S::DEGREE {
            let a = element(1 << i);
            let image = map(a);
            for j in 0..S::DEGREE {
                let b = element(1 << j);
                assert_eq!(map(a * b), image * map(b), "basis product ({i}, {j})");
            }
        }
    }
    check(tower64, Tower64::to_binary);
    check(tower128, Tower128::to_direct);
    check(quadratic, Quadratic128::to_direct);
    check(quadratic, Quadratic128::to_tower);
}

#[test]
fn all_six_direct_maps_agree_with_composition() {
    for i in 0..128 {
        let d = direct(1 << i);
        let q = quadratic(1 << i);
        let t = tower128(1 << i);
        assert_eq!(d.to_tower(), d.to_quadratic().to_tower());
        assert_eq!(d.to_quadratic(), d.to_tower().to_quadratic());
        assert_eq!(q.to_direct(), q.to_tower().to_direct());
        assert_eq!(q.to_tower(), q.to_direct().to_tower());
        assert_eq!(t.to_direct(), t.to_quadratic().to_direct());
        assert_eq!(t.to_quadratic(), t.to_direct().to_quadratic());
    }
}

#[test]
fn subfield_embeddings_and_mixed_products_commute() {
    // E(x) is a root of the Binary64 modulus in Direct128. Zero-extending
    // word 2 would yield the wrong element. Check E on all powers of x.
    let ex = direct(0xaf74_9f19_3bd0_dbfe_55f5_6e0d_cd19_46f1);
    assert_ne!(ex, direct(2));
    assert_eq!(ex.frobenius(64), ex);
    assert_eq!(ex.pow(64) + ex.pow(4) + ex.pow(3) + ex, Direct128::ONE);
    let mut power = Direct128::ONE;
    for i in 0..64 {
        let a = binary(1 << i);
        let u = a.to_tower();
        let q = Quadratic128::embed(a);
        let t = Tower128::embed(u);
        assert_eq!(q.to_tower(), t);
        assert_eq!(t.to_quadratic(), q);
        assert_eq!(q.to_direct(), power);
        assert_eq!(t.to_direct(), power);
        assert_eq!(power.to_quadratic(), q);
        assert_eq!(power.to_tower(), t);

        let value = quadratic(SAMPLE.rotate_left(i));
        let tower = value.to_tower();
        let product = value.to_direct() * power;
        assert_eq!(value.mul_base(a).to_direct(), product);
        assert_eq!(tower.mul_base(u).to_direct(), product);
        assert_eq!(value.norm().to_tower(), tower.norm());
        assert_eq!(value.trace().to_tower(), tower.trace());
        power *= ex;
    }
}
