use crate::{
    BinaryField, ExtensionField, F2, Field, QuadraticExtension, quadratic::impl_quadratic_field,
};

// The constant coordinate occupies the low half of the meaningful bits.
// Tower2 and Tower4 keep the unused high bits of their byte zero.
macro_rules! tower_field {
    ($(#[$doc:meta])* $name:ident, $word:ty, $base:ident, $linear:expr) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        #[repr(transparent)]
        pub struct $name($word);

        impl $name {
            const MASK: $word = <$word>::MAX >> (<$word>::BITS as usize - Self::DEGREE);

            const fn from_low_bits(bits: $word) -> Self {
                Self(bits & Self::MASK)
            }

            /// Reads packed tower coordinates, rejecting any nonzero unused bits.
            /// The constant coordinate is the low half at every level.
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

        impl_quadratic_field!($name, $base, $linear);
    };
}

// CompPoly's tower uses z_i^2 = z_(i-1)*z_i + 1, starting at z_0 = 1.
tower_field!(
    /// Degree-two tower field, with `z_1^2 = z_1 + 1`. Uses the low two bits of a byte.
    Tower2,
    u8,
    F2,
    F2::ONE
);
tower_field!(
    /// Degree-four tower field over [`Tower2`]. Uses the low four bits of a byte.
    Tower4,
    u8,
    Tower2,
    Tower2::new(F2::ZERO, F2::ONE)
);
tower_field!(
    /// Degree-eight tower field over [`Tower4`].
    Tower8,
    u8,
    Tower4,
    Tower4::new(Tower2::ZERO, Tower2::ONE)
);
tower_field!(
    /// Degree-sixteen tower field over [`Tower8`].
    Tower16,
    u16,
    Tower8,
    Tower8::new(Tower4::ZERO, Tower4::ONE)
);
tower_field!(
    /// Degree-thirty-two tower field over [`Tower16`].
    Tower32,
    u32,
    Tower16,
    Tower16::new(Tower8::ZERO, Tower8::ONE)
);
tower_field!(
    /// Degree-sixty-four tower field over [`Tower32`].
    Tower64,
    u64,
    Tower32,
    Tower32::new(Tower16::ZERO, Tower16::ONE)
);
tower_field!(
    /// The field with `2^128` elements in CompPoly's recursive tower basis.
    /// Each layer adjoins `z_i` with `z_i^2 + z_(i-1)*z_i + 1 = 0`,
    /// starting at `z_0 = 1` over [`F2`].
    /// Each layer packs the constant coordinate into the low half.
    Tower128,
    u128,
    Tower64,
    Tower64::new(Tower32::ZERO, Tower32::ONE)
);
