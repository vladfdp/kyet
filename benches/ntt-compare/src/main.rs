//! Same-input additive FFT comparisons against pinned upstream libraries.
//!
//! Build with `--features parallel` to run a separate four- and eight-worker suite.
//! Use `--check` to validate one application of every case without collecting samples.
//! Serial controls use `--tower-only`, `--tower-public` or `--binius-control` in a separate run.
//! Use `--reverse` for the second pass with reversed sizes and opposite order within pairs.

#[cfg(not(feature = "parallel"))]
mod tower;

use std::{hint::black_box, time::Instant};

use binius_field::{
    Ghash128b, PackedField, PackedGhash1x128b, PackedGhash2x128b, PackedGhash4x128b,
};
#[cfg(feature = "parallel")]
use binius_math::ntt::NeighborsLastMultiThread;
#[cfg(not(feature = "parallel"))]
use binius_math::ntt::NeighborsLastSingleThread;
use binius_math::{
    BinarySubspace, FieldBuffer,
    ntt::{
        AdditiveNTT as _, DomainContext,
        domain_context::{GaoMateerPreExpanded, GenericPreExpanded},
    },
};
use kyet_field::{Binary64, Binary128, BinaryField};
use kyet_polynomial::AdditiveNtt;
use p3_binary_dft::{AdditiveNtt as _, BasisNtt, ButterflyField, LchNtt};
use p3_binary_field::{Ghash128, Poly64, TowerLevel};
use p3_matrix::dense::RowMajorMatrix;

const PAIRS: usize = 10;
const SHIFT: u128 = 0x7a23_f09a_3391_ef53_ef28_23e2_24c5_b348;

fn words() -> impl Iterator<Item = u128> {
    let mut seed = 0x726f_6f74_6e74_7431u64;
    let mut next = move || {
        seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let x = (seed ^ (seed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        u128::from(x ^ (x >> 31))
    };
    std::iter::from_fn(move || Some(next() | (next() << 64)))
}

#[derive(Clone, Copy)]
struct Case {
    workers: usize,
    log_rows: usize,
    width: usize,
    shifted: bool,
    reverse: bool,
    check: bool,
}

fn time<T: Clone>(input: &T, iterations: usize, apply: &mut impl FnMut(T) -> T) -> (T, u128) {
    let mut data = input.clone();
    let start = Instant::now();
    for _ in 0..iterations {
        data = black_box(apply(black_box(data)));
    }
    (data, start.elapsed().as_nanos())
}

impl Case {
    fn compare<F: BinaryField, T: Clone>(
        self,
        label: (&str, &str),
        ours: &Vec<F>,
        theirs: &T,
        mut local: impl FnMut(Vec<F>) -> Vec<F>,
        mut external: impl FnMut(T) -> T,
        equal: impl Fn(&[F], &T) -> bool,
    ) {
        // Check a single transform before timing, even when each sample will repeat it.
        assert!(
            equal(&local(ours.clone()), &external(theirs.clone())),
            "{label:?}"
        );
        if self.check {
            return;
        }

        let iters = (1usize << 16).div_ceil(self.width << self.log_rows);
        let mut kyet = || time(ours, iters, &mut local);
        let mut other = || time(theirs, iters, &mut external);
        for sample in 0..=PAIRS {
            let first = (sample % 2 == 1) ^ self.reverse;
            let ((a, kyet_ns), (b, other_ns)) = if first {
                (kyet(), other())
            } else {
                let b = other();
                (kyet(), b)
            };
            assert!(equal(&a, &b), "{label:?} pair {sample}");
            // Warm both implementations with a full group before collecting any pairs.
            if sample != 0 {
                println!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    label.0,
                    self.workers,
                    F::DEGREE,
                    self.log_rows,
                    self.width,
                    u8::from(self.shifted),
                    label.1,
                    sample,
                    u8::from(first),
                    iters,
                    other_ns,
                    kyet_ns
                );
            }
        }
    }

    fn plonky3<P: ButterflyField + Default, F: BinaryField + Send + Sync>(
        self,
        from_word: impl Fn(u128) -> P + Copy,
        convert: impl Fn(P) -> F + Copy,
        cantor: impl Fn(usize, F) -> AdditiveNtt<F>,
    ) {
        let shift = from_word(if self.shifted { SHIFT } else { 0 });
        let plan = cantor(self.log_rows, convert(shift));
        let p3 = LchNtt::<P>::default();

        let mat = RowMajorMatrix::new(
            words()
                .take(self.width << self.log_rows)
                .map(from_word)
                .collect(),
            self.width,
        );
        let data: Vec<_> = mat.values.iter().copied().map(convert).collect();
        let equal = |a: &[F], b: &RowMajorMatrix<P>| {
            b.width == self.width && a.iter().copied().eq(b.values.iter().copied().map(convert))
        };
        let apply = |p: &AdditiveNtt<F>, mut a: Vec<F>, inverse| {
            #[cfg(feature = "parallel")]
            if self.workers > 1 {
                if inverse {
                    p.inverse_parallel(&mut a).unwrap();
                } else {
                    p.forward_parallel(&mut a).unwrap();
                }
                return a;
            }
            match (inverse, self.width) {
                (true, 1) => p.inverse(&mut a),
                (true, w) => p.inverse_batch(&mut a, w),
                (false, 1) => p.forward(&mut a),
                (false, w) => p.forward_batch(&mut a, w),
            }
            .unwrap();
            a
        };
        for op in ["forward", "inverse", "fresh-forward"] {
            if self.workers > 1 && op == "fresh-forward" {
                continue;
            }
            self.compare(
                ("p3-lch", op),
                &data,
                &mat,
                |a| {
                    if op == "fresh-forward" {
                        apply(&cantor(black_box(self.log_rows), convert(shift)), a, false)
                    } else {
                        apply(&plan, a, op == "inverse")
                    }
                },
                |b| {
                    if op == "inverse" {
                        p3.shifted_intt_batch(b, shift)
                    } else {
                        p3.shifted_ntt_batch(b, shift)
                    }
                },
                equal,
            );
        }

        // BasisNtt schedules stages serially, so it only belongs in the serial comparison.
        if self.workers > 1 {
            return;
        }
        // BasisNtt can use a separate radix-8 path even on the same Cantor domain.
        for (label, explicit) in [("p3-cantor", false), ("p3-bits", true)] {
            let basis: Vec<_> = (0..self.log_rows)
                .map(|i| {
                    if explicit {
                        from_word(1 << i)
                    } else {
                        P::cantor_basis(i)
                    }
                })
                .collect();
            let directions: Vec<_> = basis.iter().copied().map(convert).collect();
            if !explicit {
                assert_eq!(plan.basis(), directions);
            }
            let ours = if explicit {
                AdditiveNtt::new(&directions, convert(shift)).unwrap()
            } else {
                plan.clone()
            };
            let theirs = BasisNtt::new(&basis, shift);
            for (op, inverse) in [("forward", false), ("inverse", true)] {
                self.compare(
                    (label, op),
                    &data,
                    &mat,
                    |a| apply(&ours, a, inverse),
                    |mut b| {
                        if inverse {
                            theirs.inverse_batch(&mut b.values, self.width);
                        } else {
                            theirs.forward_batch(&mut b.values, self.width);
                        }
                        b
                    },
                    equal,
                );
            }
        }

        if !self.shifted && self.width == 1 {
            // Both start from a borrowed quarter-length message and allocate the output.
            let prefix = RowMajorMatrix::new(mat.values[..data.len() / 4].to_vec(), 1);
            let message = &data[..data.len() / 4];
            for op in ["padded-4x", "extend-4x"] {
                self.compare(
                    ("p3-lch", op),
                    &Vec::new(),
                    &RowMajorMatrix::new(Vec::new(), 1),
                    |previous| {
                        drop(previous);
                        let mut out = vec![F::ZERO; data.len()];
                        if op == "padded-4x" {
                            plan.forward_padded(black_box(message), &mut out).unwrap();
                        } else {
                            plan.extend(black_box(message), &mut out).unwrap();
                        }
                        out
                    },
                    |previous| {
                        drop(previous);
                        if op == "padded-4x" {
                            p3.ntt_batch_borrowed(black_box(prefix.as_view()), 2)
                        } else {
                            p3.lde_batch(black_box(&prefix).clone(), 2)
                        }
                    },
                    equal,
                );
            }
        }
    }

    // Check Plonky3's explicit-basis schedule on Binius64's own Cantor chain.
    #[cfg(not(feature = "parallel"))]
    fn binius_control(self) {
        let context = GaoMateerPreExpanded::<Ghash128b>::generate(self.log_rows);
        let basis: Vec<_> = context
            .subspace(self.log_rows)
            .basis()
            .iter()
            .map(|&x| Ghash128::from_repr(u128::from(x)))
            .collect();
        let zero = Ghash128::from_repr(0);
        let convert = |x: Ghash128| Binary128::from_bits(x.to_repr()).unwrap();
        let directions: Vec<_> = basis.iter().copied().map(convert).collect();
        let plan = AdditiveNtt::new(&directions, convert(zero)).unwrap();
        let upstream = BasisNtt::new(&basis, zero);
        let input: Vec<_> = words()
            .take(1 << self.log_rows)
            .map(Ghash128::from_repr)
            .collect();
        let data = input.iter().copied().map(convert).collect();
        self.compare(
            ("p3-binius", "forward"),
            &data,
            &input,
            |mut a| {
                plan.forward(&mut a).unwrap();
                a
            },
            |mut b| {
                upstream.forward(&mut b);
                b
            },
            |a, b| a.iter().copied().eq(b.iter().copied().map(convert)),
        );
        self.binius_plan::<PackedGhash1x128b>("binius64", context);
        self.binius_plan::<PackedGhash2x128b>(
            "binius64",
            GaoMateerPreExpanded::generate(self.log_rows),
        );
        self.binius_plan::<PackedGhash4x128b>(
            "binius64",
            GaoMateerPreExpanded::generate(self.log_rows),
        );
    }

    // Binius64 implements the optimized forward direction on an unshifted domain.
    // Its highest Cantor vector differs from Plonky3's. Read the actual ordered basis.
    fn binius<P: PackedField<Scalar = Ghash128b>>(self) {
        self.binius_plan::<P>("binius64", GaoMateerPreExpanded::generate(self.log_rows));

        // Plonky3's Cantor directions are independent, starting at one. Use the
        // same points and coefficients as both Plonky3 paths for a direct ranking.
        let basis = (0..self.log_rows)
            .map(|i| Ghash128b::new(Ghash128::cantor_basis(i).to_repr()))
            .collect::<Vec<_>>();
        let common = BinarySubspace::new_unchecked(basis);
        self.binius_plan::<P>(
            "binius64-p3",
            GenericPreExpanded::generate_from_subspace(&common),
        );
    }

    fn binius_plan<P: PackedField<Scalar = Ghash128b>>(
        self,
        label: &str,
        context: impl DomainContext<Field = Ghash128b> + Sync,
    ) {
        let convert = |x: Ghash128b| Binary128::from_bits(x.into()).unwrap();
        let basis: Vec<_> = context
            .subspace(self.log_rows)
            .basis()
            .iter()
            .copied()
            .map(convert)
            .collect();
        let zero = convert(Ghash128b::new(0));
        let plan = if label == "binius64-p3" {
            let plan = AdditiveNtt::<Binary128>::cantor(self.log_rows, zero).unwrap();
            assert_eq!(basis, plan.basis());
            plan
        } else {
            AdditiveNtt::new(&basis, zero).unwrap()
        };
        #[cfg(not(feature = "parallel"))]
        let upstream = NeighborsLastSingleThread::new(context);
        #[cfg(feature = "parallel")]
        let upstream = NeighborsLastMultiThread::new(context, self.workers.ilog2() as usize);
        let input: Vec<_> = words()
            .take(1 << self.log_rows)
            .map(Ghash128b::new)
            .collect();
        let data = input.iter().copied().map(convert).collect();
        let packed = FieldBuffer::<P>::from_values(&input);
        self.compare(
            (&format!("{label}-{}x", P::WIDTH), "forward"),
            &data,
            &packed,
            |mut a| {
                #[cfg(not(feature = "parallel"))]
                plan.forward(&mut a).unwrap();
                #[cfg(feature = "parallel")]
                plan.forward_parallel(&mut a).unwrap();
                a
            },
            |mut b| {
                upstream.forward_transform(b.as_mut_view(), 0, 0);
                b
            },
            |a, b| a.iter().copied().eq(b.iter_scalars().map(convert)),
        );
    }
}

fn main() {
    let mut reverse = false;
    let mut check = false;
    #[cfg(not(feature = "parallel"))]
    let mut control = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--reverse" => reverse = true,
            "--check" => check = true,
            #[cfg(not(feature = "parallel"))]
            "--tower-only" | "--tower-public" | "--binius-control" if control.is_none() => {
                control = Some(arg)
            }
            _ => panic!("unrecognized or incompatible argument {arg}"),
        }
    }
    if !check {
        println!(
            "external\tworkers\tbits\tlog_rows\twidth\tshifted\top\tpair\tkyet_first\titers\texternal_ns\tkyet_ns"
        );
    }
    #[cfg(not(feature = "parallel"))]
    run(1, reverse, check, control.as_deref());
    #[cfg(feature = "parallel")]
    for workers in if reverse { [8, 4] } else { [4, 8] } {
        rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .unwrap()
            .install(|| {
                assert_eq!(rayon::current_num_threads(), workers);
                run(workers, reverse, check);
            });
    }
}

fn run(
    workers: usize,
    reverse: bool,
    check: bool,
    #[cfg(not(feature = "parallel"))] control: Option<&str>,
) {
    #[cfg(feature = "parallel")]
    let mut shapes = [(16, 1), (18, 1), (20, 1), (22, 1)];
    #[cfg(not(feature = "parallel"))]
    let mut shapes = [(8, 1), (12, 1), (12, 8), (16, 1), (16, 8), (20, 1)];
    if reverse {
        shapes.reverse();
    }
    for (log_rows, width) in shapes {
        #[cfg(not(feature = "parallel"))]
        if control.is_some() && width != 1 {
            continue;
        }
        for shifted in [false, true] {
            let case = Case {
                workers,
                log_rows,
                width,
                shifted,
                reverse,
                check,
            };
            #[cfg(not(feature = "parallel"))]
            if let Some(control) = control {
                if control != "--binius-control" {
                    case.towers(control == "--tower-public");
                } else if !shifted {
                    case.binius_control();
                }
                continue;
            }
            case.plonky3(
                |x| Poly64::new(x as u64),
                |x| Binary64::from_bits(x.to_bits()).unwrap(),
                |log, shift| AdditiveNtt::<Binary64>::cantor(log, shift).unwrap(),
            );
            case.plonky3(
                Ghash128::from_repr,
                |x| Binary128::from_bits(x.to_repr()).unwrap(),
                |log, shift| AdditiveNtt::<Binary128>::cantor(log, shift).unwrap(),
            );
            #[cfg(not(feature = "parallel"))]
            if width == 1 {
                case.towers(false);
            }
            if !shifted && width == 1 {
                case.binius::<PackedGhash1x128b>();
                case.binius::<PackedGhash2x128b>();
                case.binius::<PackedGhash4x128b>();
            }
        }
        eprintln!("workers={workers} checked 2^{log_rows} rows × {width} columns");
    }
}
