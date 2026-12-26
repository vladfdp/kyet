//! Native tower inputs and outputs with all necessary conversions inside each transform.

use super::{
    AdditiveNtt, Binary64, Binary128, Options, Runner, SHIFT, Shape, candidates, measure, peers,
};
use binius_field::{
    Ghash128b, PackedField, PackedGhash1x128b, PackedGhash2x128b, PackedGhash4x128b,
};
use binius_math::{
    FieldBuffer,
    ntt::{AdditiveNTT as _, NeighborsLastSingleThread},
};
use kyet_field::{Field, Tower64, Tower128};
use p3_binary_dft::{AdditiveNtt as _, BasisNtt, LchNtt, PolyBasisNtt};
use p3_binary_field::{
    BinaryField8, BinaryField16, BinaryField32, BinaryField64, BinaryField128, Ghash128, Poly64,
    TowerLevel,
};
use p3_matrix::dense::RowMajorMatrix;

// The same little-endian tower word is a row of smaller tower coordinates.
// Every twiddle must lie in that subfield. No basis change or permutation
// separates these matrix entries from the caller's native input bytes.
macro_rules! narrow {
    ($inv:expr,$runners:expr, $shape:expr, $basis:expr, $native:ty, $small:ty, $bits:literal) => {{
        if $shape.log_rows <= $bits && size_of::<$small>() < size_of::<$native>() {
            let width = size_of::<$native>() / size_of::<$small>();
            assert_eq!(size_of::<$small>() * 8, $bits);
            let columns: Vec<_> = (0..$shape.log_rows).map(<$small>::cantor_basis).collect();
            for (p, q) in columns.iter().zip(&$basis) {
                assert_eq!(u128::from(p.to_repr()), u128::from(q.to_bits()));
            }
            let coordinate =
                move |x: $native, j: usize| <$small>::from_repr((x.to_bits() >> ($bits * j)) as _);
            let prepare = move |values: &[$native]| {
                let mut data = Vec::with_capacity(width * values.len());
                for &x in values {
                    data.extend((0..width).map(|j| coordinate(x, j)));
                }
                RowMajorMatrix::new(data, width)
            };
            let equal = move |data: &RowMajorMatrix<$small>, expected: &[$native]| {
                data.width == width
                    && data.values.iter().copied().eq(expected
                        .iter()
                        .flat_map(|&x| (0..width).map(move |j| coordinate(x, j))))
            };
            let explicit = BasisNtt::new(&columns, <$small>::from_repr(0));
            let lch = LchNtt::<$small>::default();
            $runners.push(Runner::new(
                concat!("p3-lch-", stringify!($bits)),
                "peer",
                prepare,
                move |m| {
                    if $inv {
                        lch.shifted_intt_batch(m, <$small>::from_repr(0))
                    } else {
                        lch.shifted_ntt_batch(m, <$small>::from_repr(0))
                    }
                },
                equal,
            ));
            $runners.push(Runner::new(
                concat!("p3-basis-", stringify!($bits)),
                "peer",
                prepare,
                move |mut m| {
                    if $inv {
                        explicit.inverse_batch(&mut m.values, width)
                    } else {
                        explicit.forward_batch(&mut m.values, width)
                    };
                    m
                },
                equal,
            ));
        }
    }};
}

macro_rules! tower_case {
    ($name:ident, $binary:ty, $native:ty, $peer:ty, $extra:ident) => {
        /// Compares the same tower-coordinate words on the mapped Cantor domain.
        pub(super) fn $name<const INV: bool>(options: &Options, shape: Shape) {
            assert_eq!(shape.width, 1);
            let from_word = |x: u128| <$native>::from_bits(x as _).unwrap();
            let shift = from_word(if options.shifted { SHIFT } else { 0 });
            let plan = AdditiveNtt::<$binary>::cantor(shape.log_rows, shift.to_binary()).unwrap();
            let basis: Vec<_> = plan.basis().iter().map(|x| x.to_tower()).collect();
            let scratch = || vec![<$binary>::ZERO; shape.len()];
            let mut reference_scratch = scratch();
            let mut fixed = scratch();
            let mut public = scratch();
            let mut runners = vec![
                Runner::local("kyet", |v| {
                    if INV {
                        plan.inverse_tower(v, &mut fixed).unwrap()
                    } else {
                        plan.forward_tower(v, &mut fixed).unwrap()
                    }
                }),
                Runner::local("kyet-public", |v| {
                    if INV {
                        plan.inverse_tower_public(v, &mut public).unwrap()
                    } else {
                        plan.forward_tower_public(v, &mut public).unwrap()
                    }
                }),
            ];
            peers::plonky3::<INV, _, _>(&mut runners, shape, shift, &basis, |x| {
                <$peer>::from_repr(x.to_bits())
            });
            $extra::<INV>(&mut runners, &plan, shift);
            #[cfg(all(
                target_arch = "aarch64",
                target_endian = "little",
                target_feature = "neon"
            ))]
            if options.bytes {
                super::bytes::add(&mut runners, &basis, |x| x.to_bits().to_le_bytes());
            }
            #[cfg(target_endian = "little")]
            if !options.shifted {
                narrow!(INV, runners, shape, basis, $native, BinaryField8, 8);
                narrow!(INV, runners, shape, basis, $native, BinaryField16, 16);
                narrow!(INV, runners, shape, basis, $native, BinaryField32, 32);
                narrow!(INV, runners, shape, basis, $native, BinaryField64, 64);
            }
            if !options.peers_only {
                if let Some(prepared) = plan.prepare_tower_bytes() {
                    runners.push(Runner::local("prepared", move |v| {
                        if INV {
                            prepared.inverse(v).unwrap()
                        } else {
                            prepared.forward(v).unwrap()
                        }
                    }));
                }
                if !INV {
                    candidates::$name(&mut runners, shape, shift.to_binary(), options);
                }
            }
            measure(
                options,
                shape,
                |v| {
                    if INV {
                        plan.inverse_tower(v, &mut reference_scratch).unwrap()
                    } else {
                        plan.forward_tower(v, &mut reference_scratch).unwrap()
                    }
                },
                from_word,
                &mut runners,
            );
        }
    };
}
tower_case!(tower64, Binary64, Tower64, BinaryField64, mapped64);
tower_case!(tower128, Binary128, Tower128, BinaryField128, mapped128);

fn mapped64<const INV: bool>(
    runners: &mut Vec<Runner<'_, Tower64>>,
    plan: &AdditiveNtt<Binary64>,
    shift: Tower64,
) {
    // Plonky3 has no dedicated PolyBasisNtt at 64 bits. Give its public maps
    // the same reusable scratch convention as kyet.
    let basis: Vec<_> = (0..plan.basis().len()).map(Poly64::cantor_basis).collect();
    let mut scratch = vec![Poly64::new(0); plan.size()];
    let lch = LchNtt::<Poly64>::default();
    let shift = Poly64::from(BinaryField64::from_repr(shift.to_bits()));
    let explicit = BasisNtt::new(&basis, shift);
    let mut reuse = vec![Poly64::new(0); plan.size()];
    let prepare = |values: &[Tower64]| {
        values
            .iter()
            .map(|x| BinaryField64::from_repr(x.to_bits()))
            .collect::<Vec<_>>()
    };
    let equal = |data: &Vec<BinaryField64>, expected: &[Tower64]| {
        data.iter()
            .map(|x| x.to_repr())
            .eq(expected.iter().map(|x| x.to_bits()))
    };
    runners.push(Runner::new(
        "p3-mapped-basis",
        "peer",
        prepare,
        move |mut data| {
            for (dst, &v) in reuse.iter_mut().zip(&data) {
                *dst = v.into();
            }
            if INV {
                explicit.inverse(&mut reuse)
            } else {
                explicit.forward(&mut reuse)
            };
            for (dst, &v) in data.iter_mut().zip(&reuse) {
                *dst = v.into();
            }
            data
        },
        equal,
    ));
    runners.push(Runner::new(
        "p3-mapped",
        "peer",
        prepare,
        move |mut data| {
            for (dst, &v) in scratch.iter_mut().zip(&data) {
                *dst = v.into();
            }
            let input = RowMajorMatrix::new(std::mem::take(&mut scratch), 1);
            scratch = if INV {
                lch.shifted_intt_batch(input, shift)
            } else {
                lch.shifted_ntt_batch(input, shift)
            }
            .values;
            for (dst, &v) in data.iter_mut().zip(&scratch) {
                *dst = v.into();
            }
            data
        },
        equal,
    ));
}

fn mapped128<const INV: bool>(
    runners: &mut Vec<Runner<'_, Tower128>>,
    plan: &AdditiveNtt<Binary128>,
    shift: Tower128,
) {
    let shift = BinaryField128::from_repr(shift.to_bits());
    let matrix = |values: &[Tower128]| {
        RowMajorMatrix::new(
            values
                .iter()
                .map(|x| BinaryField128::from_repr(x.to_bits()))
                .collect(),
            1,
        )
    };
    let equal = |data: &RowMajorMatrix<BinaryField128>, expected: &[Tower128]| {
        data.width == 1
            && data
                .values
                .iter()
                .map(|x| x.to_repr())
                .eq(expected.iter().map(|x| x.to_bits()))
    };
    runners.push(Runner::new(
        "p3-fused",
        "peer",
        matrix,
        move |data| {
            if INV {
                PolyBasisNtt.shifted_intt_batch(data, shift)
            } else {
                PolyBasisNtt.shifted_ntt_batch(data, shift)
            }
        },
        equal,
    ));
    let basis: Vec<_> = (0..plan.basis().len())
        .map(Ghash128::cantor_basis)
        .collect();
    let explicit = BasisNtt::new(&basis, Ghash128::from(shift));
    let mut scratch = vec![Ghash128::from_repr(0); plan.size()];
    runners.push(Runner::new(
        "p3-mapped-basis",
        "peer",
        matrix,
        move |mut data| {
            for (dst, &v) in scratch.iter_mut().zip(&data.values) {
                *dst = v.into();
            }
            if INV {
                explicit.inverse(&mut scratch)
            } else {
                explicit.forward(&mut scratch)
            };
            for (dst, &v) in data.values.iter_mut().zip(&scratch) {
                *dst = v.into();
            }
            data
        },
        equal,
    ));
    // The pinned NeighborsLastSingleThread inverse is unimplemented.
    if !INV && shift.to_repr() == 0 {
        // Compose Plonky3's tower maps with the packed Binius64 GHASH paths.
        add_binius::<PackedGhash1x128b>(runners, plan, 10);
        add_binius::<PackedGhash2x128b>(runners, plan, 10);
        add_binius::<PackedGhash4x128b>(runners, plan, 10);
        if plan.basis().len() > 10 {
            add_binius::<PackedGhash1x128b>(runners, plan, 12);
            add_binius::<PackedGhash2x128b>(runners, plan, 12);
        }
    }
}

fn add_binius<P: PackedField<Scalar = Ghash128b> + 'static>(
    runners: &mut Vec<Runner<'_, Tower128>>,
    plan: &AdditiveNtt<Binary128>,
    cut: usize,
) {
    let mut transform = NeighborsLastSingleThread::new(peers::binius_domain(plan.basis()));
    transform.log_base_len = cut;
    let mut scratch = FieldBuffer::<P>::zeros(plan.basis().len());
    runners.push(Runner::new(
        format!("binius-mapped-{}x-{cut}", P::WIDTH),
        "peer",
        |input: &[Tower128]| {
            input
                .iter()
                .map(|x| BinaryField128::from_repr(x.to_bits()))
                .collect::<Vec<_>>()
        },
        move |mut data| {
            for (dst, chunk) in scratch.as_mut().iter_mut().zip(data.chunks_exact(P::WIDTH)) {
                *dst = P::from_fn(|i| Ghash128b::new(Ghash128::from(chunk[i]).to_repr()));
            }
            transform.forward_transform(scratch.as_mut_view(), 0, 0);
            for (dst, v) in data.iter_mut().zip(scratch.iter_scalars()) {
                *dst = Ghash128::from_repr(u128::from(v)).into();
            }
            data
        },
        |data, expected| {
            data.iter()
                .map(|x| x.to_repr())
                .eq(expected.iter().map(|x| x.to_bits()))
        },
    ));
}
