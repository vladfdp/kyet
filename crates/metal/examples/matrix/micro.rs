//! MT02 and MT03 use the same factors on CPU and GPU. One column exposes
//! serial dependency cost. Two rows expose independent product throughput.
use super::{Inputs, measure, reverse};
use kyet_field::{Binary64, Field, Quadratic128};
use kyet_metal::{Error, MetalContext, ProductKernel};
use std::hint::black_box;

fn cpu<F: Field>(input: &[F], columns: usize) -> Vec<F> {
    if columns == 1 {
        return vec![input[1..].iter().fold(input[0], |a, &b| a * b)];
    }
    let (a, b) = input.split_at(columns);
    a.iter().zip(b).map(|(&x, &y)| x * y).collect()
}

fn run_field<F: Field>(
    gpu: &mut MetalContext,
    field: &str,
    sample: fn(&mut Inputs) -> F,
    products: fn(&mut MetalContext, &[F], usize, ProductKernel) -> Result<Vec<F>, Error>,
) {
    use ProductKernel::*;
    let mut shapes = [("independent", 65_536, 2), ("chain", 1, 4_097)];
    let mut paths = [
        ("cpu", None),
        ("ref32", Some(Reference32)),
        ("ref64", Some(Reference64)),
        ("kara", Some(Karatsuba)),
    ];
    if reverse() {
        paths.reverse();
        shapes.reverse();
    }
    for (shape, columns, rows) in shapes {
        let input = Inputs::new(42).table(rows * columns, sample);
        let expected = cpu(&input, columns);
        let bytes = (input.len() + columns) * size_of::<F>();
        for (name, kernel) in paths {
            gpu.clear();
            let id = format!("micro/{field}/{shape}/{name}");
            let peak = if kernel.is_some() { 2 * bytes } else { bytes };
            measure(
                &id,
                peak,
                || {
                    let factors = black_box(&input);
                    match kernel {
                        None => (cpu(factors, columns), None),
                        Some(kernel) => {
                            let output = products(gpu, factors, columns, kernel).unwrap();
                            (output, gpu.gpu_seconds())
                        }
                    }
                },
                |result| assert_eq!(*result, expected, "{id}"),
            );
        }
    }
}

fn base(rng: &mut Inputs) -> Binary64 {
    Binary64::from_bits(rng.word()).unwrap()
}

fn extension(rng: &mut Inputs) -> Quadratic128 {
    Quadratic128::new(base(rng), base(rng))
}

pub(super) fn run(gpu: &mut MetalContext) {
    if reverse() {
        run_field(
            gpu,
            "extension",
            extension,
            MetalContext::extension_products,
        );
        run_field(gpu, "base", base, MetalContext::base_products);
    } else {
        run_field(gpu, "base", base, MetalContext::base_products);
        run_field(
            gpu,
            "extension",
            extension,
            MetalContext::extension_products,
        );
    }
    gpu.clear();
}
