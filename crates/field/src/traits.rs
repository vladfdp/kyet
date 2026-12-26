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
        // Each step preserves result * self^exponent while consuming the low bit.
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

    /// Returns `self * factor` for a factor shared across a loop.
    ///
    /// The factor may be a runtime value. Implementations can expose
    /// factor-only work for the compiler to move outside the loop.
    /// The default uses ordinary multiplication. No allocation.
    #[inline]
    fn mul_by_constant(self, factor: Self) -> Self {
        self * factor
    }

    /// Whether this build specializes [`Self::mul_pair`] for the field.
    ///
    /// Callers may use this hint to choose a loop layout. The result of a
    /// multiplication is independent of the hint.
    const HAS_SPECIALIZED_MUL_PAIR: bool = false;

    /// Multiplies two independent elements by the same factor, preserving their order.
    ///
    /// The default applies [`Self::mul_by_constant`] to each element. No allocation.
    #[inline]
    fn mul_pair(values: [Self; 2], factor: Self) -> [Self; 2] {
        values.map(|x| x.mul_by_constant(factor))
    }

    /// Returns `self^(2^power)`. The default uses repeated squaring.
    ///
    /// After [`Self::DEGREE`] squarings every element returns to itself, so
    /// only the remainder of `power` modulo the degree is needed.
    /// The built-in fields combine short runs of squares, conjugation and
    /// precomputed linear maps in the native basis without allocating.
    fn frobenius(mut self, power: usize) -> Self {
        for _ in 0..(power % Self::DEGREE) {
            self = self.square();
        }
        self
    }

    /// Returns the unique square root.
    fn sqrt(self) -> Self {
        // One more squaring completes a full Frobenius cycle.
        self.frobenius(Self::DEGREE - 1)
    }
}

/// An extension with a chosen unital embedding of `Base` and an ordered
/// basis over `Base`.
///
/// The embedding preserves zero, one, addition, and multiplication. Coordinates
/// describe an element in the chosen basis independently of physical storage.
/// For example, [`crate::Quadratic128`] embeds a scalar as its constant term.
///
/// ```
/// use kyet_field::{Binary64, ExtensionField, Field, Quadratic128};
///
/// let x = Binary64::from_bits(2).unwrap();
/// let y = Quadratic128::new(Binary64::ZERO, Binary64::ONE);
/// let value = y.mul_base(x).add_base(Binary64::ONE);
/// assert_eq!(value, y * Quadratic128::embed(x) + Quadratic128::ONE);
///
/// let mut coordinates = [Binary64::ZERO; 2];
/// value.write_coordinates(&mut coordinates).unwrap();
/// assert_eq!(coordinates, [Binary64::ONE, x]);
/// assert_eq!(Quadratic128::from_coordinates(&coordinates), Some(value));
/// ```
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

    /// Adds a base-field scalar to this extension-field element.
    fn add_base(self, scalar: Base) -> Self {
        self + Self::embed(scalar)
    }

    /// Multiplies this extension-field element by a base-field scalar.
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

    /// Evaluates `a + b*X` at the other root of the defining quadratic.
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
