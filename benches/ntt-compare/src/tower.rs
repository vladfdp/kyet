//! Include both coordinate changes in every transform on native tower words.

use kyet_field::{Field, Tower64, Tower128};
use p3_binary_dft::{AdditiveNtt as Transform, PolyBasisNtt};
use p3_binary_field::{BinaryField64, BinaryField128};

use super::*;

fn apply<P: TowerLevel>(
    transform: &impl Transform<P>,
    input: RowMajorMatrix<P>,
    shift: P,
    inverse: bool,
) -> RowMajorMatrix<P> {
    if inverse {
        transform.shifted_intt_batch(input, shift)
    } else {
        transform.shifted_ntt_batch(input, shift)
    }
}

impl Case {
    /// Compare tower transforms using public input tables only when requested.
    pub(super) fn towers(self, public: bool) {
        macro_rules! compare {
            ($field:ty, $tower:ty, $peer:ty, $label:expr, $external:expr) => {{
                let to_local = |x: $peer| <$tower>::from_bits(x.to_repr()).unwrap();
                let shift = <$peer>::from_repr(if self.shifted { SHIFT as _ } else { 0 });
                let plan =
                    AdditiveNtt::<$field>::cantor(self.log_rows, to_local(shift).to_binary())
                        .unwrap();
                for (i, &v) in plan.basis().iter().enumerate() {
                    assert_eq!(v.to_tower(), to_local(<$peer>::cantor_basis(i)));
                }
                let n = 1 << self.log_rows;
                let input = RowMajorMatrix::new(
                    words()
                        .take(n)
                        .map(|w| <$peer>::from_repr(w as _))
                        .collect(),
                    1,
                );
                let data = input.values.iter().copied().map(to_local).collect();
                let mut scratch = vec![<$field>::ZERO; n];
                let label = if public {
                    concat!($label, "-public")
                } else {
                    $label
                };
                for (op, inverse) in [("forward", false), ("inverse", true)] {
                    self.compare(
                        (label, op),
                        &data,
                        &input,
                        |mut a| {
                            match (public, inverse) {
                                (true, true) => plan.inverse_tower_public(&mut a, &mut scratch),
                                (true, false) => plan.forward_tower_public(&mut a, &mut scratch),
                                (false, true) => plan.inverse_tower(&mut a, &mut scratch),
                                (false, false) => plan.forward_tower(&mut a, &mut scratch),
                            }
                            .unwrap();
                            a
                        },
                        |b| $external(b, shift, inverse),
                        |a, b| a.iter().copied().eq(b.values.iter().copied().map(to_local)),
                    );
                }
            }};
        }

        let native64 = LchNtt::<BinaryField64>::default();
        let native128 = LchNtt::<BinaryField128>::default();
        compare!(
            Binary64,
            Tower64,
            BinaryField64,
            "p3-tower-lch",
            |m, s, i| apply(&native64, m, s, i)
        );
        compare!(
            Binary128,
            Tower128,
            BinaryField128,
            "p3-tower-lch",
            |m, s, i| apply(&native128, m, s, i)
        );
        compare!(
            Binary128,
            Tower128,
            BinaryField128,
            "p3-tower-poly",
            |m, s, i| apply(&PolyBasisNtt, m, s, i)
        );

        // Plonky3 has no dedicated PolyBasisNtt for 64-bit tower input. Compose its
        // public conversions with LchNtt<Poly64> and give it reusable scratch too.
        let poly64 = LchNtt::<Poly64>::default();
        let mut poly_words = vec![Poly64::new(0); 1 << self.log_rows];
        compare!(
            Binary64,
            Tower64,
            BinaryField64,
            "p3-tower-poly",
            |mut m: RowMajorMatrix<BinaryField64>, s: BinaryField64, i| {
                for (dst, &x) in poly_words.iter_mut().zip(&m.values) {
                    *dst = x.into();
                }
                let input = RowMajorMatrix::new(std::mem::take(&mut poly_words), 1);
                poly_words = apply(&poly64, input, s.into(), i).values;
                for (dst, &x) in m.values.iter_mut().zip(&poly_words) {
                    *dst = x.into();
                }
                m
            }
        );
    }
}
