//! Isolated product throughput and dependency-chain experiments.

use crate::{
    Coordinate, Error, MetalContext, batch::collect_host, dispatch::Job, fold::coordinates,
};
use kyet_field::{Binary64, Quadratic128};

/// A fixed-access product implementation for arithmetic experiments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductKernel {
    /// Masked shift and XOR using two 32-bit limbs.
    Reference32,
    /// Masked shift and XOR using one 64-bit limb.
    Reference64,
    /// Spaced-bit products and Karatsuba recombination.
    Karatsuba,
}

impl MetalContext {
    /// Returns one Binary64 product per column of the row-major input.
    ///
    /// The table must have positive width and at least two complete rows.
    /// Two rows give independent products and one column gives a serial chain.
    /// Uses shared buffers sized for the input and result, plus the returned vector.
    /// Failure to reserve the result returns [`Error::Allocation`].
    pub fn base_products(
        &mut self,
        input: &[Binary64],
        columns: usize,
        kernel: ProductKernel,
    ) -> Result<Vec<Binary64>, Error> {
        let name = match kernel {
            ProductKernel::Reference32 => "base_ref32",
            ProductKernel::Reference64 => "base_ref64",
            ProductKernel::Karatsuba => "base_kara",
        };
        self.products(input, columns, name, |x| [x.to_bits()])
    }

    /// Returns one Quadratic128 product per column of the row-major input.
    ///
    /// Uses the same shape and scratch rules as [`Self::base_products`],
    /// with the constant coordinate first in each 16-byte element.
    pub fn extension_products(
        &mut self,
        input: &[Quadratic128],
        columns: usize,
        kernel: ProductKernel,
    ) -> Result<Vec<Quadratic128>, Error> {
        let name = match kernel {
            ProductKernel::Reference32 => "extension_ref32",
            ProductKernel::Reference64 => "extension_ref64",
            ProductKernel::Karatsuba => "extension_kara",
        };
        self.products(input, columns, name, coordinates)
    }

    fn products<F: Coordinate, const WORDS: usize>(
        &mut self,
        input: &[F],
        columns: usize,
        name: &'static str,
        encode: impl Fn(F) -> [u64; WORDS],
    ) -> Result<Vec<F>, Error> {
        if columns == 0 || !input.len().is_multiple_of(columns) || input.len() / columns < 2 {
            return Err(Error::Shape);
        }
        // Every row-major shader element index fits in a uint, as do the
        // two dimensions passed as the low and high halves of one word.
        if input.len() > u32::MAX as usize {
            return Err(Error::Limit);
        }
        let rows = input.len() / columns;
        let mut src = self.take(input.len() * WORDS * 8, false)?;
        let dst = self.take(columns * WORDS * 8, false)?;
        for (&value, output) in input.iter().zip(src.words_mut().chunks_exact_mut(WORDS)) {
            output.copy_from_slice(&encode(value));
        }
        self.submit(&[Job {
            name,
            buffers: [Some(&src), Some(&dst), None],
            params: &[columns as u64 | ((rows as u64) << 32)],
            threads: columns,
            group: 0,
        }])?;
        let results = collect_host(dst.words().chunks_exact(WORDS).map(F::decode));
        self.recycle(src);
        self.recycle(dst);
        results
    }
}

#[test]
#[ignore = "requires an Apple GPU"]
fn partial_groups_and_dependent_products() {
    use kyet_field::Field;
    let mut gpu = MetalContext::new().unwrap();
    let kernel = ProductKernel::Reference32;
    assert_eq!(gpu.base_products(&[], 0, kernel), Err(Error::Shape));
    assert_eq!(
        gpu.base_products(&[Binary64::ONE], 1, kernel),
        Err(Error::Shape)
    );
    assert_eq!(
        gpu.base_products(&[Binary64::ONE; 3], 2, kernel),
        Err(Error::Shape)
    );
    let input: Vec<_> = (0..35 * 9)
        .map(|i| Binary64::from_bits((1u64 << (i % 64)) ^ (1 << 63) ^ 3).unwrap())
        .collect();
    let wide: Vec<_> = input
        .iter()
        .zip(input.iter().rev())
        .map(|(&a, &b)| Quadratic128::new(a, b))
        .collect();
    for kernel in [
        ProductKernel::Reference32,
        ProductKernel::Reference64,
        ProductKernel::Karatsuba,
    ] {
        let base = gpu.base_products(&input, 35, kernel).unwrap();
        let extension = gpu.extension_products(&wide, 35, kernel).unwrap();
        for i in 0..35 {
            assert_eq!(
                base[i],
                input[i..]
                    .iter()
                    .step_by(35)
                    .fold(Binary64::ONE, |a, &b| a * b)
            );
            assert_eq!(
                extension[i],
                wide[i..]
                    .iter()
                    .step_by(35)
                    .fold(Quadratic128::ONE, |a, &b| a * b)
            );
        }
    }
}
