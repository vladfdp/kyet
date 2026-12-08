//! Representation-level binary polynomial arithmetic.

/// Multiplies two polynomial-basis words by shifting and reducing modulo
/// `X^degree + modulus_low`. Bit `i` is the coefficient of `X^i`.
/// Both inputs and `modulus_low` must fit in `degree` bits, where `degree`
/// is between 1 and 128 inclusive.
pub(crate) fn mul_mod(
    mut multiplicand: u128,
    mut multiplier: u128,
    degree: u32,
    modulus_low: u128,
) -> u128 {
    let high_bit = 1 << (degree - 1);
    let mut product = 0;
    while multiplier != 0 {
        if multiplier & 1 != 0 {
            product ^= multiplicand;
        }
        multiplier >>= 1;

        // Multiply by X and reduce the X^degree term if the top bit was set.
        let carry = multiplicand & high_bit != 0;
        multiplicand = (multiplicand & (high_bit - 1)) << 1;
        if carry {
            multiplicand ^= modulus_low;
        }
    }
    product
}
