use crate::{
    BinaryField, ExtensionField, F2, Field, QuadraticExtension,
    quadratic::{impl_quadratic_field, inverse_by_norm},
};

// Multiplication by z_i sends (a,b) to (b,a + z_(i-1)*b).
trait MulGenerator {
    fn mul_generator(self) -> Self;
}

impl MulGenerator for F2 {
    fn mul_generator(self) -> Self {
        self
    }
}

// The constant coordinate occupies the low half of the meaningful bits.
// Tower2 and Tower4 keep the unused high bits of their byte zero.
macro_rules! tower_field {
    ($(#[$doc:meta])* $name:ident, $word:ty, $base:ident, $linear:expr, $inverse:expr) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        #[repr(transparent)]
        pub struct $name($word);

        impl MulGenerator for $name {
            #[inline]
            fn mul_generator(self) -> Self {
                let (a, b) = self.into_components();
                Self::new(b, a + b.mul_generator())
            }
        }

        impl $name {
            const MASK: $word = <$word>::MAX >> (<$word>::BITS as usize - Self::DEGREE);

            /// Squares using the first Frobenius power in packed coordinates.
            #[inline]
            fn square_frobenius(self) -> Self {
                self.frobenius_map(1)
            }

            /// Applies a Frobenius power in packed tower coordinates.
            #[inline(always)]
            fn frobenius_map(self, power: usize) -> Self {
                let power = power % Self::DEGREE;
                if power == 0 {
                    return self;
                }
                // Tower4's four-column scan is cheaper than its conjugation.
                if Self::DEGREE != 4 && power == Self::DEGREE / 2 {
                    return self.conjugate();
                }
                let bits = crate::conversions::tower_frobenius::<{ Self::DEGREE }>(
                    self.0 as u128, power, |bits| Self(bits as $word).conjugate().0 as u128,
                );
                Self(bits as $word)
            }

            const fn from_low_bits(bits: $word) -> Self {
                Self(bits & Self::MASK)
            }

            /// Reads packed tower coordinates with the constant half low at every level.
            ///
            /// Returns `None` if any bit at index [`BinaryField::DEGREE`] or
            /// higher is set. Only [`Tower2`] and [`Tower4`] have unused bits.
            pub const fn from_bits(bits: $word) -> Option<Self> {
                let value = Self::from_low_bits(bits);
                if value.0 == bits { Some(value) } else { None }
            }

            /// Returns the packed tower coordinates, constant half low at each level.
            /// Bit `j` is the coefficient of the product of `z_(k+1)` for the
            /// set bits `k` of `j`. Bit zero corresponds to the empty product, one.
            pub const fn to_bits(self) -> $word {
                self.0
            }

            /// Constructs the element `c0 + c1*Z` for this layer's generator `Z`.
            pub const fn new(c0: $base, c1: $base) -> Self {
                Self((c0.to_bits() as $word) | ((c1.to_bits() as $word) << $base::DEGREE))
            }

            /// Returns the constant and linear coordinates in that order.
            pub const fn into_components(self) -> ($base, $base) {
                (
                    $base::from_low_bits(self.0 as _),
                    $base::from_low_bits((self.0 >> $base::DEGREE) as _),
                )
            }
        }

        impl core::ops::Add for $name {
            type Output = Self;

            #[allow(clippy::suspicious_arithmetic_impl)]
            fn add(self, rhs: Self) -> Self {
                Self(self.0 ^ rhs.0)
            }
        }

        impl_quadratic_field!($name, $base, $linear, $inverse, square_frobenius);
    };
}

// CompPoly's tower uses z_i^2 = z_(i-1)*z_i + 1, starting at z_0 = 1.
tower_field!(
    /// The quadratic extension of [`F2`] with `z_1^2 = z_1 + 1`.
    /// Uses the low two bits of a byte.
    Tower2,
    u8,
    F2,
    F2::ONE,
    |a: Tower2| (!a.is_zero()).then_some(a.conjugate())
);
tower_field!(
    /// The quadratic extension of [`Tower2`] with `z_2^2 = z_1*z_2 + 1`.
    ///
    /// The low four bits of a byte correspond to `[1, z_1, z_2, z_1*z_2]`.
    ///
    /// ```
    /// use kyet_field::{Field, Tower2, Tower4};
    ///
    /// let z1 = Tower2::from_bits(0b10).unwrap();
    /// let z2 = Tower4::new(Tower2::ZERO, Tower2::ONE);
    /// assert_eq!(z2.to_bits(), 0b0100);
    /// assert_eq!(z2.square().into_components(), (Tower2::ONE, z1));
    /// assert_eq!(Tower4::from_bits(0b1_0000), None);
    /// ```
    Tower4,
    u8,
    Tower2,
    Tower2::new(F2::ZERO, F2::ONE),
    // In Tower2 every nonzero norm is inverted by conjugation.
    |a: Tower4| (!a.is_zero()).then_some(a.conjugate().mul_base(a.norm().conjugate()))
);
tower_field!(
    /// The quadratic extension of [`Tower4`] with `z_3^2 = z_2*z_3 + 1`.
    Tower8,
    u8,
    Tower4,
    Tower4::new(Tower2::ZERO, Tower2::ONE),
    inverse_by_norm
);
tower_field!(
    /// The quadratic extension of [`Tower8`] with `z_4^2 = z_3*z_4 + 1`.
    Tower16,
    u16,
    Tower8,
    Tower8::new(Tower4::ZERO, Tower4::ONE),
    inverse_by_norm
);
tower_field!(
    /// The quadratic extension of [`Tower16`] with `z_5^2 = z_4*z_5 + 1`.
    /// With PMULL, inversion uses the constant subfield of [`Tower64`].
    Tower32,
    u32,
    Tower16,
    Tower16::new(Tower8::ZERO, Tower8::ONE),
    |a: Tower32| if crate::arithmetic::PMULL {
        Tower64::embed(a)
            .try_inverse()
            .map(|x| x.into_components().0)
    } else {
        inverse_by_norm(a)
    }
);
tower_field!(
    /// The quadratic extension of [`Tower32`] with `z_6^2 = z_5*z_6 + 1`.
    /// Inversion uses the Itoh–Tsujii chain in [`crate::Binary64`] and converts back.
    Tower64,
    u64,
    Tower32,
    Tower32::new(Tower16::ZERO, Tower16::ONE),
    |a: Tower64| a.to_binary().try_inverse().map(|v| v.to_tower())
);
tower_field!(
    /// The quadratic extension of [`Tower64`] with `z_7^2 = z_6*z_7 + 1`.
    ///
    /// CompPoly's recursive tower gives this field `2^128` elements.
    /// Each layer adjoins `z_i` with `z_i^2 + z_(i-1)*z_i + 1 = 0`,
    /// starting at `z_0 = 1` over [`F2`].
    /// Each layer packs the constant coordinate into the low half.
    /// Inversion uses [`crate::Quadratic128`] to reduce to a single
    /// [`crate::Binary64`] inversion, then converts back.
    Tower128,
    u128,
    Tower64,
    Tower64::new(Tower32::ZERO, Tower32::ONE),
    |a: Tower128| inverse_by_norm(a.to_quadratic()).map(|v| v.to_tower())
);
