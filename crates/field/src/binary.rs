use core::ops::{Add, Mul};

use crate::{
    BinaryField, Field,
    arithmetic::{PMULL, mul_binary64, mul_binary128, reduce64, square_binary128, square_limb},
};

/// Implements the operators shared by fields of characteristic two.
/// Every element is its own additive inverse, so subtraction is addition.
macro_rules! impl_binary_ops {
    ($field:ty) => {
        impl core::ops::AddAssign for $field {
            fn add_assign(&mut self, rhs: Self) {
                *self = *self + rhs;
            }
        }

        impl core::ops::Sub for $field {
            type Output = Self;

            fn sub(self, rhs: Self) -> Self {
                core::ops::Add::add(self, rhs)
            }
        }

        impl core::ops::SubAssign for $field {
            fn sub_assign(&mut self, rhs: Self) {
                *self = *self - rhs;
            }
        }

        impl core::ops::MulAssign for $field {
            fn mul_assign(&mut self, rhs: Self) {
                *self = *self * rhs;
            }
        }

        impl core::ops::Div for $field {
            type Output = Self;

            fn div(self, rhs: Self) -> Self {
                core::ops::Mul::mul(
                    self,
                    $crate::Field::try_inverse(rhs).expect("division by zero"),
                )
            }
        }

        impl core::ops::DivAssign for $field {
            fn div_assign(&mut self, rhs: Self) {
                *self = *self / rhs;
            }
        }

        impl core::ops::Neg for $field {
            type Output = Self;

            fn neg(self) -> Self {
                self
            }
        }
    };
}

pub(crate) use impl_binary_ops;

/// The prime field with two elements, represented by a Boolean.
///
/// `false` represents zero and `true` represents one. Addition is XOR and
/// multiplication is AND.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct F2(bool);

impl F2 {
    // The bottom tower layer splits and joins bits in const constructors.
    pub(crate) const fn from_low_bits(bits: u8) -> Self {
        Self(bits & 1 != 0)
    }

    pub(crate) const fn to_bits(self) -> u8 {
        self.0 as u8
    }
}

impl From<bool> for F2 {
    fn from(value: bool) -> Self {
        Self(value)
    }
}

impl From<F2> for bool {
    fn from(value: F2) -> Self {
        value.0
    }
}

impl Field for F2 {
    const ZERO: Self = Self(false);
    const ONE: Self = Self(true);

    fn square(self) -> Self {
        self
    }

    fn try_inverse(self) -> Option<Self> {
        self.0.then_some(self)
    }
}

impl BinaryField for F2 {
    const DEGREE: usize = 1;
}

impl Add for F2 {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self(self.0 != rhs.0)
    }
}

impl Mul for F2 {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self {
        Self(self.0 && rhs.0)
    }
}

impl_binary_ops!(F2);

/// The field with `2^64` elements defined by `X^64 + X^4 + X^3 + X + 1`.
/// Bit `i` stores the coefficient of `X^i`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Binary64(u64);

impl Binary64 {
    pub(crate) const X: Self = Self(0b10);

    /// Multiplies by X, folding the leading bit with the low modulus terms.
    #[inline]
    pub(crate) fn mul_generator(self) -> Self {
        Self((self.0 << 1) ^ (0x1b & 0u64.wrapping_sub(self.0 >> 63)))
    }

    /// Constructs an element from its coefficient word. Every word is valid.
    pub const fn from_bits(bits: u64) -> Option<Self> {
        Some(Self(bits))
    }

    /// Returns the polynomial coefficients as a word.
    pub const fn to_bits(self) -> u64 {
        self.0
    }
}

impl Field for Binary64 {
    const ZERO: Self = Self(0);
    const ONE: Self = Self(1);

    /// Uses ordinary multiplication on PMULL and bit spreading otherwise.
    #[inline]
    fn square(self) -> Self {
        if PMULL {
            return self * self;
        }
        Self(reduce64(square_limb(self.0)))
    }

    fn try_inverse(self) -> Option<Self> {
        // Fermat's little theorem gives a^(-1) = a^(2^64 - 2).
        (!self.is_zero()).then(|| self.pow(u128::from(u64::MAX) - 1))
    }
}

impl BinaryField for Binary64 {
    const DEGREE: usize = 64;

    /// Squares directly for short runs and composes native maps for longer runs.
    #[inline]
    fn frobenius(self, power: usize) -> Self {
        const FIRST_MAP: usize = if PMULL { 12 } else { 4 };
        let k = power % Self::DEGREE;
        if k < FIRST_MAP {
            return (0..k).fold(self, |x, _| x.square());
        }
        self.frobenius_map(k)
    }
}

impl Add for Binary64 {
    type Output = Self;

    #[allow(clippy::suspicious_arithmetic_impl)]
    fn add(self, rhs: Self) -> Self {
        Self(self.0 ^ rhs.0)
    }
}

impl Mul for Binary64 {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: Self) -> Self {
        Self(mul_binary64(self.0, rhs.0))
    }
}

impl_binary_ops!(Binary64);

/// The field with `2^128` elements defined by `X^128 + X^7 + X^2 + X + 1`.
/// Bit `i` stores the coefficient of `X^i` in CompPoly's GHASH polynomial basis.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Binary128(u128);

impl Binary128 {
    /// Constructs an element from its coefficient word. Every word is valid.
    pub const fn from_bits(bits: u128) -> Option<Self> {
        Some(Self(bits))
    }

    /// Returns the polynomial coefficients as a word.
    pub const fn to_bits(self) -> u128 {
        self.0
    }
}

impl Field for Binary128 {
    const ZERO: Self = Self(0);
    const ONE: Self = Self(1);

    /// Squares the two polynomial limbs independently, then reduces them.
    #[inline]
    fn square(self) -> Self {
        Self(square_binary128(self.0))
    }

    fn try_inverse(self) -> Option<Self> {
        // Fermat's little theorem gives a^(-1) = a^(2^128 - 2).
        (!self.is_zero()).then(|| self.pow(u128::MAX - 1))
    }
}

impl BinaryField for Binary128 {
    const DEGREE: usize = 128;

    /// Squares directly for short runs and composes native maps for longer runs.
    #[inline]
    fn frobenius(self, power: usize) -> Self {
        const FIRST_MAP: usize = if PMULL { 12 } else { 6 };
        let k = power % Self::DEGREE;
        if k < FIRST_MAP {
            return (0..k).fold(self, |x, _| x.square());
        }
        self.frobenius_map(k)
    }
}

impl Add for Binary128 {
    type Output = Self;

    #[allow(clippy::suspicious_arithmetic_impl)]
    fn add(self, rhs: Self) -> Self {
        Self(self.0 ^ rhs.0)
    }
}

impl Mul for Binary128 {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: Self) -> Self {
        Self(mul_binary128(self.0, rhs.0))
    }
}

impl_binary_ops!(Binary128);
