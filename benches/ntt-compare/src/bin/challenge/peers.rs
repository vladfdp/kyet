//! Exact-domain third-party controls. Input packing and verification are untimed.

use super::{Binary64, Binary128, BinaryField, Runner, Shape};
use binius_field::{
    Ghash128b, PackedField, PackedGhash1x128b, PackedGhash2x128b, PackedGhash4x128b,
};
use binius_math::{
    BinarySubspace, FieldBuffer,
    ntt::{AdditiveNTT as _, NeighborsLastSingleThread, domain_context::GenericPreExpanded},
};
use p3_binary_dft::{AdditiveNtt as _, BasisNtt, ButterflyField, LchNtt};
use p3_binary_field::{Ghash128, Poly64, TowerLevel};
use p3_matrix::dense::RowMajorMatrix;

/// Adds native LCH and explicit-basis controls for the same ordered directions.
pub(super) fn plonky3<
    'a,
    const INV: bool,
    F: BinaryField + 'a,
    P: ButterflyField + Default + 'a,
>(
    runners: &mut Vec<Runner<'a, F>>,
    shape: Shape,
    shift: F,
    basis: &[F],
    convert: impl Fn(F) -> P + Copy + 'a,
) {
    let basis: Vec<_> = basis.iter().copied().map(convert).collect();
    for (i, &v) in basis.iter().enumerate() {
        assert_eq!(P::cantor_basis(i), v);
    }
    let width = shape.width;
    let shift = convert(shift);
    let matrix =
        move |data: &[F]| RowMajorMatrix::new(data.iter().copied().map(convert).collect(), width);
    let equal = move |data: &RowMajorMatrix<P>, expected: &[F]| {
        data.width == width
            && data
                .values
                .iter()
                .copied()
                .eq(expected.iter().copied().map(convert))
    };
    let lch = LchNtt::<P>::default();
    let explicit = BasisNtt::new(&basis, shift);
    runners.push(Runner::new(
        "p3-lch",
        "peer",
        matrix,
        move |data| {
            if INV {
                lch.shifted_intt_batch(data, shift)
            } else {
                lch.shifted_ntt_batch(data, shift)
            }
        },
        equal,
    ));
    runners.push(Runner::new(
        "p3-basis",
        "peer",
        matrix,
        move |mut data| {
            if INV {
                explicit.inverse_batch(&mut data.values, width)
            } else {
                explicit.forward_batch(&mut data.values, width)
            };
            data
        },
        equal,
    ));
}

/// Adds both Plonky3 Poly64 schedules for these field words.
pub(super) fn binary64(
    runners: &mut Vec<Runner<'_, Binary64>>,
    shape: Shape,
    shift: Binary64,
    basis: &[Binary64],
) {
    plonky3::<false, _, _>(runners, shape, shift, basis, |x| Poly64::new(x.to_bits()));
}

/// Adds both Plonky3 Ghash128 schedules for these field words.
pub(super) fn binary128(
    runners: &mut Vec<Runner<'_, Binary128>>,
    shape: Shape,
    shift: Binary128,
    basis: &[Binary128],
) {
    plonky3::<false, _, _>(runners, shape, shift, basis, |x| {
        Ghash128::from_repr(x.to_bits())
    });
}

/// Expands Binius64's twiddles for the same ordered domain used by the other runners.
pub(super) fn binius_domain(basis: &[Binary128]) -> GenericPreExpanded<Ghash128b> {
    let directions = basis
        .iter()
        .map(|x| Ghash128b::new(x.to_bits()))
        .collect::<Vec<_>>();
    // These are the directions of an already validated kyet Cantor domain.
    let subspace = BinarySubspace::new_unchecked(directions);
    GenericPreExpanded::generate_from_subspace(&subspace)
}

/// Includes all upstream packing widths and optional recursion thresholds.
pub(super) fn binius<'a>(
    runners: &mut Vec<Runner<'a, Binary128>>,
    shape: Shape,
    domain: &'a GenericPreExpanded<Ghash128b>,
    cuts: &[usize],
) {
    for &cut in cuts {
        packed::<PackedGhash1x128b>(runners, shape, domain, cut);
        packed::<PackedGhash2x128b>(runners, shape, domain, cut);
        packed::<PackedGhash4x128b>(runners, shape, domain, cut);
    }
}

fn packed<'a, P: PackedField<Scalar = Ghash128b> + 'a>(
    runners: &mut Vec<Runner<'a, Binary128>>,
    shape: Shape,
    domain: &'a GenericPreExpanded<Ghash128b>,
    cut: usize,
) {
    let mut plan = NeighborsLastSingleThread::new(domain);
    plan.log_base_len = cut;
    // The column index occupies the least significant bits. Stopping before
    // those layers leaves exactly log_rows butterfly layers in every column.
    let skip_late = shape.width.ilog2() as usize;
    runners.push(Runner::new(
        format!("binius-{}x-{cut}", P::WIDTH),
        "peer",
        |input: &[Binary128]| {
            let input: Vec<_> = input.iter().map(|x| Ghash128b::new(x.to_bits())).collect();
            FieldBuffer::<P>::from_values(&input)
        },
        move |mut data| {
            plan.forward_transform(data.as_mut_view(), 0, skip_late);
            data
        },
        |data, expected| {
            data.iter_scalars()
                .map(u128::from)
                .eq(expected.iter().map(|x| x.to_bits()))
        },
    ));
}
