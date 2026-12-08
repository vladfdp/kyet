use core::{
    fmt::Debug,
    ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign},
};

/// A scalar field element with by-value arithmetic.
///
/// Division and division assignment panic if the divisor is zero. Use
/// [`Field::try_inverse`] for fallible inversion.
pub trait Field:
    Copy
    + Eq
    + Debug
    + Add<Output = Self>
    + AddAssign
    + Sub<Output = Self>
    + SubAssign
    + Mul<Output = Self>
    + MulAssign
    + Div<Output = Self>
    + DivAssign
    + Neg<Output = Self>
{
    /// The additive identity.
    const ZERO: Self;
    /// The multiplicative identity.
    const ONE: Self;

    /// Returns whether this element is the additive identity.
    fn is_zero(&self) -> bool {
        *self == Self::ZERO
    }

    /// Returns whether this element is the multiplicative identity.
    fn is_one(&self) -> bool {
        *self == Self::ONE
    }

    /// Returns this element multiplied by itself.
    fn square(self) -> Self {
        self * self
    }

    /// Returns the multiplicative inverse, or `None` if the element is zero.
    fn try_inverse(self) -> Option<Self>;

    /// Raises the element to an integer power. Exponent zero returns `ONE`
    /// for every element, including zero.
    fn pow(mut self, mut exponent: u128) -> Self {
        let mut result = Self::ONE;
        while exponent != 0 {
            if exponent & 1 == 1 {
                result *= self;
            }
            exponent >>= 1;
            if exponent != 0 {
                self = self.square();
            }
        }
        result
    }
}

/// A finite field of characteristic two.
pub trait BinaryField: Field {
    /// The positive dimension over `GF(2)`. The field has `2^DEGREE` elements.
    const DEGREE: usize;

    /// Applies repeated squaring `power` times, reduced modulo the degree.
    fn frobenius(mut self, power: usize) -> Self {
        for _ in 0..(power % Self::DEGREE) {
            self = self.square();
        }
        self
    }

    /// Returns the unique square root.
    fn sqrt(self) -> Self {
        self.frobenius(Self::DEGREE - 1)
    }
}

/// An extension with a chosen unital embedding of `Base` and an ordered
/// basis over `Base`.
///
/// Each implementation specifies its embedding and basis. The interface
/// describes the field relationship independently of physical storage.
pub trait ExtensionField<Base: Field>: Field {
    /// The positive dimension of `Self` over `Base`.
    const RELATIVE_DEGREE: usize;

    /// Applies the chosen embedding to a base-field element.
    fn embed(base: Base) -> Self;

    /// Reconstructs an element from coordinates in the implementation's
    /// basis order. Returns `None` unless the length equals `RELATIVE_DEGREE`.
    fn from_coordinates(coordinates: &[Base]) -> Option<Self>;

    /// Writes coordinates in the implementation's basis order.
    /// Returns `None` and leaves the buffer intact unless its length equals
    /// `RELATIVE_DEGREE`.
    fn write_coordinates(&self, output: &mut [Base]) -> Option<()>;

    /// Adds the embedded base-field scalar.
    fn add_base(self, scalar: Base) -> Self {
        self + Self::embed(scalar)
    }

    /// Multiplies by the embedded base-field scalar.
    fn mul_base(self, scalar: Base) -> Self {
        self * Self::embed(scalar)
    }
}

/// An extension of relative degree two with ordered basis `[1, X]`.
///
/// Its chosen generator `X` satisfies the implementation's defining monic,
/// irreducible, separable quadratic. Components represent `a + b*X` and use
/// the same order as extension coordinates.
pub trait QuadraticExtension<Base: Field>: ExtensionField<Base> {
    /// Constructs `a + b*X` from its constant and linear coordinates.
    fn from_components(a: Base, b: Base) -> Self;

    /// Returns the constant and linear coordinates in that order.
    fn components(self) -> (Base, Base);

    /// Applies the nonidentity automorphism over the base field.
    fn conjugate(self) -> Self;

    /// Returns the product with the conjugate, expressed in the base field.
    fn norm(self) -> Base {
        (self * self.conjugate()).components().0
    }

    /// Returns the sum with the conjugate, expressed in the base field.
    fn trace(self) -> Base {
        (self + self.conjugate()).components().0
    }
}
