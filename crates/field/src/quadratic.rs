use crate::{Binary64, BinaryField, ExtensionField, Field, QuadraticExtension};

/// Defines a concrete quadratic field with the relation `X^2 = linear*X + 1`.
macro_rules! quadratic_field {
    ($(#[$doc:meta])* $name:ident, $base:ident, $linear:expr) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub struct $name {
            c0: $base,
            c1: $base,
        }

        impl $name {
            const LINEAR: $base = $linear;

            /// Constructs the element `c0 + c1*X`.
            pub const fn new(c0: $base, c1: $base) -> Self {
                Self { c0, c1 }
            }

            /// Returns the constant and linear coordinates in that order.
            pub const fn into_components(self) -> ($base, $base) {
                (self.c0, self.c1)
            }
        }

        impl Field for $name {
            const ZERO: Self = Self::new($base::ZERO, $base::ZERO);
            const ONE: Self = Self::new($base::ONE, $base::ZERO);

            fn try_inverse(self) -> Option<Self> {
                // Dividing the conjugate by the norm gives the inverse.
                let inverse_norm = self.norm().try_inverse()?;
                Some(self.conjugate().mul_base(inverse_norm))
            }
        }

        impl BinaryField for $name {
            const DEGREE: usize = 2 * $base::DEGREE;
        }

        impl ExtensionField<$base> for $name {
            const RELATIVE_DEGREE: usize = 2;

            fn embed(base: $base) -> Self {
                Self::new(base, $base::ZERO)
            }

            fn from_coordinates(coordinates: &[$base]) -> Option<Self> {
                let &[c0, c1] = coordinates else {
                    return None;
                };
                Some(Self::new(c0, c1))
            }

            fn write_coordinates(&self, output: &mut [$base]) -> Option<()> {
                let [c0, c1] = output else {
                    return None;
                };
                *c0 = self.c0;
                *c1 = self.c1;
                Some(())
            }

            fn add_base(self, scalar: $base) -> Self {
                Self::new(self.c0 + scalar, self.c1)
            }

            fn mul_base(self, scalar: $base) -> Self {
                Self::new(self.c0 * scalar, self.c1 * scalar)
            }
        }

        impl QuadraticExtension<$base> for $name {
            fn from_components(a: $base, b: $base) -> Self {
                Self::new(a, b)
            }

            fn components(self) -> ($base, $base) {
                self.into_components()
            }

            fn conjugate(self) -> Self {
                // The second root is X + LINEAR in characteristic two.
                Self::new(self.c0 + self.c1 * Self::LINEAR, self.c1)
            }

            fn norm(self) -> $base {
                // The linear terms cancel and X * (X + LINEAR) is one.
                self.c0 * self.conjugate().c0 + self.c1.square()
            }
        }

        impl core::ops::Add for $name {
            type Output = Self;

            fn add(self, rhs: Self) -> Self {
                Self::new(self.c0 + rhs.c0, self.c1 + rhs.c1)
            }
        }

        impl core::ops::Mul for $name {
            type Output = Self;

            fn mul(self, rhs: Self) -> Self {
                // Substitute X^2 = LINEAR*X + 1.
                let degree_two = self.c1 * rhs.c1;
                Self::new(
                    self.c0 * rhs.c0 + degree_two,
                    self.c0 * rhs.c1 + self.c1 * rhs.c0 + degree_two * Self::LINEAR,
                )
            }
        }

        $crate::binary::impl_binary_ops!($name);
    };
}

pub(crate) use quadratic_field;

quadratic_field!(
    /// A quadratic extension of [`Binary64`] with `2^128` elements.
    /// The defining polynomial is `Y^2 + x*Y + 1`, where `x` is the
    /// residue of `X` in the base field. The basis is `[1, Y]`.
    Quadratic128,
    Binary64,
    Binary64::X
);
