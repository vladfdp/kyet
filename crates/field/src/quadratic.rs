use crate::{Binary64, BinaryField, ExtensionField, Field, QuadraticExtension};

/// Computes the [Itoh–Tsujii] inverse relative to the quadratic's base field.
/// For base size q, the conjugate is a^q and the norm is a^(q+1).
///
/// [Itoh–Tsujii]: https://en.wikipedia.org/wiki/Itoh%E2%80%93Tsujii_inversion_algorithm
#[inline]
pub(crate) fn inverse_by_norm<B: Field, E: QuadraticExtension<B>>(a: E) -> Option<E> {
    let inverse_norm = a.norm().try_inverse()?;
    Some(a.conjugate().mul_base(inverse_norm))
}

/// Shared arithmetic for a quadratic with `X^2 = linear*X + 1`.
/// Each representation supplies addition, `new` and `into_components`.
macro_rules! impl_quadratic_field {
    ($name:ident, $base:ident, $linear:expr, $inverse:expr $(, $square:ident)?) => {
        impl $name {
            const LINEAR: $base = $linear;
        }

        impl Field for $name {
            const ZERO: Self = Self::new($base::ZERO, $base::ZERO);
            const ONE: Self = Self::new($base::ONE, $base::ZERO);

            $(
                /// Squares the element in its native basis.
                #[inline]
                fn square(self) -> Self {
                    self.$square()
                }
            )?

            /// Returns the inverse, or `None` for zero.
            fn try_inverse(self) -> Option<Self> {
                $inverse(self)
            }
        }

        impl BinaryField for $name {
            const DEGREE: usize = 2 * $base::DEGREE;

            /// Applies Frobenius in the native basis, reducing the power modulo the degree.
            #[inline]
            fn frobenius(self, power: usize) -> Self {
                self.frobenius_map(power)
            }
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
                (*c0, *c1) = self.into_components();
                Some(())
            }

            fn add_base(self, scalar: $base) -> Self {
                let (a, b) = self.into_components();
                Self::new(a + scalar, b)
            }

            #[inline]
            fn mul_base(self, scalar: $base) -> Self {
                let (a, b) = self.into_components();
                Self::new(a * scalar, b * scalar)
            }
        }

        impl QuadraticExtension<$base> for $name {
            fn from_components(a: $base, b: $base) -> Self {
                Self::new(a, b)
            }

            fn components(self) -> ($base, $base) {
                self.into_components()
            }

            /// Applies the half-degree Frobenius power.
            #[inline]
            fn conjugate(self) -> Self {
                // The second root is X + LINEAR in characteristic two.
                let (a, b) = self.into_components();
                Self::new(a + b.mul_generator(), b)
            }

            /// Returns the product with the conjugate in the base field.
            #[inline]
            fn norm(self) -> $base {
                // The linear terms cancel and X * (X + LINEAR) is one.
                let (a, b) = self.into_components();
                a * (a + b.mul_generator()) + b.square()
            }
        }

        impl core::ops::Mul for $name {
            type Output = Self;

            #[inline]
            fn mul(self, rhs: Self) -> Self {
                let (a, b) = self.into_components();
                let (c, d) = rhs.into_components();
                // X^2 = 1 + LINEAR*X. Reuse the constant term in the
                // Karatsuba cross product: ad + bc = (a+b)(c+d) + (ac+bd).
                let degree_two = b * d;
                let constant = a * c + degree_two;
                Self::new(
                    constant,
                    (a + b) * (c + d) + constant + degree_two * Self::LINEAR,
                )
            }
        }

        $crate::binary::impl_binary_ops!($name);
    };
}

pub(crate) use impl_quadratic_field;

/// A quadratic extension of [`Binary64`] with `2^128` elements.
///
/// The defining polynomial is `Y^2 + x*Y + 1`, where `x` is the
/// residue of `X` in the base field. In the basis `[1, Y]`, [`Self::embed`]
/// sends `a` to `(a, 0)` and [`Self::mul_base`] scales both coordinates.
/// Inversion scales the conjugate by the inverse of the norm in [`Binary64`].
/// Use [`Self::to_binary`] to express the result in the [`crate::Binary128`] basis.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Quadratic128 {
    c0: Binary64,
    c1: Binary64,
}

impl Quadratic128 {
    // Y² = 1 + xY, so (a + bY)² = (a + b)² + x b² Y.
    #[inline]
    fn square_coordinates(self) -> Self {
        let (a, b) = self.into_components();
        Self::new((a + b).square(), b.square().mul_generator())
    }

    /// Constructs the element `c0 + c1*Y`.
    pub const fn new(c0: Binary64, c1: Binary64) -> Self {
        Self { c0, c1 }
    }

    /// Returns the constant and linear coordinates in that order.
    pub const fn into_components(self) -> (Binary64, Binary64) {
        (self.c0, self.c1)
    }
}

impl core::ops::Add for Quadratic128 {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self::new(self.c0 + rhs.c0, self.c1 + rhs.c1)
    }
}

impl_quadratic_field!(
    Quadratic128,
    Binary64,
    Binary64::X,
    inverse_by_norm,
    square_coordinates
);
