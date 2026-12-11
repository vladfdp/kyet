use crate::{
    BinaryField, ExtensionField, F2, Field, QuadraticExtension, quadratic::quadratic_field,
};

// CompPoly's tower uses z_i^2 = z_(i-1)*z_i + 1, starting at z_0 = 1.
quadratic_field!(
    /// Degree-two tower field, with `z_1^2 = z_1 + 1`.
    Tower2,
    F2,
    F2::ONE
);
quadratic_field!(
    /// Degree-four tower field over [`Tower2`].
    Tower4,
    Tower2,
    Tower2::new(F2::ZERO, F2::ONE)
);
quadratic_field!(
    /// Degree-eight tower field over [`Tower4`].
    Tower8,
    Tower4,
    Tower4::new(Tower2::ZERO, Tower2::ONE)
);
quadratic_field!(
    /// Degree-sixteen tower field over [`Tower8`].
    Tower16,
    Tower8,
    Tower8::new(Tower4::ZERO, Tower4::ONE)
);
quadratic_field!(
    /// Degree-thirty-two tower field over [`Tower16`].
    Tower32,
    Tower16,
    Tower16::new(Tower8::ZERO, Tower8::ONE)
);
quadratic_field!(
    /// Degree-sixty-four tower field over [`Tower32`].
    Tower64,
    Tower32,
    Tower32::new(Tower16::ZERO, Tower16::ONE)
);
quadratic_field!(
    /// The field with `2^128` elements in CompPoly's recursive tower basis.
    /// Each layer adjoins `z_i` with `z_i^2 + z_(i-1)*z_i + 1 = 0`,
    /// starting at `z_0 = 1` over [`F2`].
    /// Each layer stores the constant coordinate followed by the linear one.
    Tower128,
    Tower64,
    Tower64::new(Tower32::ZERO, Tower32::ONE)
);
