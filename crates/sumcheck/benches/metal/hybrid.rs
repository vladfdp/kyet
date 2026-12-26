//! Isolated macOS whole-proof comparison using Metal for the first binding only.
//! Build with rustc and the three workspace rlibs plus the Swift bridge dylib.

use kyet_field::{Binary64 as B, ExtensionField, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, equality_hypercube};
use kyet_sumcheck::{
    Circuit, Direct, Gate::*, Prover, RoundPolynomial, Table, Verifier, initial_claim,
};
use std::{env, hint::black_box, time::Instant};

mod bridge {
    use super::{B, Mle, Q};
    use std::{
        ffi::{CString, c_char},
        marker::PhantomData,
        rc::Rc,
        sync::atomic::{AtomicBool, Ordering},
    };

    unsafe extern "C" {
        fn kyet_metal_init(path: *const c_char) -> i32;
        fn kyet_metal_fold(
            words: *const u64,
            output: *mut u64,
            word_count: usize,
            r0: u64,
            r1: u64,
            bits: u32,
        ) -> i32;
    }

    /// The bridge has process-global state. Keep its only handle on one thread.
    pub(super) struct Metal(PhantomData<Rc<()>>);

    impl Metal {
        /// Loads both pipelines once from a trusted path to the repository shader.
        pub(super) fn new(path: &str) -> Self {
            static STARTED: AtomicBool = AtomicBool::new(false);
            assert!(cfg!(all(
                target_endian = "little",
                target_pointer_width = "64"
            )));
            let path = CString::new(path).expect("interior NUL in shader path");
            assert!(
                !STARTED.swap(true, Ordering::Relaxed),
                "bridge already used"
            );
            // SAFETY: the UTF-8 string is NUL-terminated and lives through this
            // sole call. The bridge reads it synchronously and retains no pointer.
            let status = unsafe { kyet_metal_init(path.as_ptr()) };
            assert_eq!(status, 0, "Metal initialization failed");
            Self(PhantomData)
        }

        /// Packs complete columns, waits for dispatch and decodes each coordinate.
        pub(super) fn fold(&mut self, columns: &[Mle<B>], r: Q, bits: u32) -> Vec<Mle<Q>> {
            assert!(matches!(bits, 32 | 64));
            assert!((2..=3).contains(&columns.len()));
            let n = columns[0].evaluations().len();
            assert!(n.is_power_of_two() && (2..=(1 << 18)).contains(&n));
            assert!(columns.iter().all(|c| c.evaluations().len() == n));
            let count = n * columns.len();
            let mut words = Vec::with_capacity(count);
            for column in columns {
                words.extend(column.evaluations().iter().map(|x| x.to_bits()));
            }
            assert_eq!(words.len(), count);
            let mut output = vec![0u64; count];
            let (r0, r1) = r.into_components();
            // SAFETY: these two distinct allocations are aligned, initialized
            // and live for count u64s each. The count is even and <= 3 * 2^18,
            // so byte lengths fit Swift Int and the pair count fits Metal uint.
            // Swift must copy input before use, wait for the GPU, write at most
            // count output words and retain neither pointer, even on failure.
            let status = unsafe {
                kyet_metal_fold(
                    words.as_ptr(),
                    output.as_mut_ptr(),
                    count,
                    r0.to_bits(),
                    r1.to_bits(),
                    bits,
                )
            };
            assert_eq!(status, 0, "Metal fold failed ({bits} bits, {count} words)");
            drop(words);
            output
                .chunks_exact(n)
                .map(|column| {
                    let values = column
                        .chunks_exact(2)
                        .map(|v| Q::new(B::from_bits(v[0]).unwrap(), B::from_bits(v[1]).unwrap()))
                        .collect();
                    Mle::from_evaluations(values).unwrap()
                })
                .collect()
        }
    }
}

use bridge::Metal;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Method {
    Cpu,
    Restart,
    Metal32,
    Metal64,
}

const METHODS: [Method; 4] = [
    Method::Cpu,
    Method::Restart,
    Method::Metal32,
    Method::Metal64,
];

impl Method {
    fn name(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Restart => "restart",
            Self::Metal32 => "metal32",
            Self::Metal64 => "metal64",
        }
    }
}

// SplitMix64, matching the CPU fixtures and the isolated fold experiment.
fn next(seed: &mut u64) -> B {
    *seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut x = *seed;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    B::from_bits(x ^ (x >> 31)).unwrap()
}

struct Case<'a> {
    circuit: Circuit<Q>,
    columns: &'a [Mle<B>],
    tables: Vec<Table<'a>>,
    point: Vec<Q>,
    sum: Q,
    openings: Vec<Q>,
}

impl<'a> Case<'a> {
    fn new(columns: &'a [Mle<B>], point: Vec<Q>) -> Self {
        let circuit = match columns.len() {
            2 => Circuit::new(2, vec![Input(0), Input(1), Mul(0, 1)], 2),
            3 => Circuit::new(
                3,
                vec![Input(0), Input(1), Input(2), Mul(0, 1), Mul(3, 2)],
                4,
            ),
            _ => unreachable!(),
        }
        .unwrap();
        let tables: Vec<_> = columns.iter().map(Table::Base).collect();
        let sum = initial_claim(&circuit, point.len(), &tables).unwrap();
        // Evaluate each original by an independent equality-weight dot product.
        let weights = equality_hypercube(&point).unwrap();
        let openings = columns
            .iter()
            .map(|c| {
                weights
                    .iter()
                    .zip(c.evaluations())
                    .fold(Q::ZERO, |s, (&w, &x)| s + w * Q::embed(x))
            })
            .collect();
        Self {
            circuit,
            columns,
            tables,
            point,
            sum,
            openings,
        }
    }

    fn finish(
        &self,
        start: usize,
        mut prover: Prover<'_>,
        mut verifier: Verifier<Q>,
        mut observe: impl FnMut(usize, &RoundPolynomial<Q>),
    ) -> Q {
        for i in start..self.point.len() {
            let g = prover.round_polynomial().unwrap();
            observe(i, &g);
            verifier.receive_round(g).unwrap();
            let r = black_box(self.point[i]);
            verifier.bind(r).unwrap();
            prover.bind(r).unwrap();
        }
        let terminal = verifier.finish().unwrap();
        let opened = prover.finish().unwrap();
        assert_eq!(terminal.point, self.point);
        let independent = black_box(self.openings.as_slice());
        assert_eq!(opened.as_slice(), independent);
        terminal.check(&self.circuit, independent).unwrap();
        terminal.value
    }

    // The restart arm exposes the same fold_ext used inside ordinary bind.
    // Check both CPU and device outputs against full extension multiplication.
    fn check_fold(&self, folded: &[Mle<Q>], r: Q) {
        assert_eq!(folded.len(), self.columns.len());
        for (src, dst) in self.columns.iter().zip(folded) {
            assert_eq!(src.evaluations().len(), dst.evaluations().len() * 2);
            for (ab, &got) in src.evaluations().chunks_exact(2).zip(dst.evaluations()) {
                let a = Q::embed(ab[0]);
                let b = Q::embed(ab[1]);
                assert_eq!(got, (Q::ONE - r) * a + r * b);
            }
        }
    }

    fn prove<const CHECK: bool>(
        &self,
        metal: &mut Metal,
        method: Method,
        trace: &[RoundPolynomial<Q>],
    ) -> Q {
        let n = self.point.len();
        let (sum, mut prover) =
            Prover::prepare_direct(&self.circuit, n, &self.tables, Direct::Simd).unwrap();
        assert_eq!(sum, self.sum);
        let mut verifier = Verifier::new(&self.circuit, n, self.sum).unwrap();
        let observe = |i: usize, g: &RoundPolynomial<Q>| {
            if CHECK {
                assert_eq!(g, &trace[i]);
            }
        };
        let g = prover.round_polynomial().unwrap();
        observe(0, &g);
        verifier.receive_round(g).unwrap();
        let r = black_box(self.point[0]);
        verifier.bind(r).unwrap();
        if method == Method::Cpu {
            prover.bind(r).unwrap();
            return self.finish(1, prover, verifier, observe);
        }

        // Re-enter on the restricted tables under the same verifier. Its
        // claim already equals the first accepted polynomial evaluated at r.
        drop(prover);
        let folded = match method {
            Method::Cpu => unreachable!(),
            Method::Restart => self
                .columns
                .iter()
                .map(|c| c.fold_ext(r).unwrap())
                .collect(),
            Method::Metal32 => metal.fold(self.columns, r, 32),
            Method::Metal64 => metal.fold(self.columns, r, 64),
        };
        if CHECK {
            self.check_fold(&folded, r);
        }
        let tables: Vec<_> = folded.iter().map(Table::Extension).collect();
        let rest = Prover::direct(
            &self.circuit,
            n - 1,
            &tables,
            Some(verifier.claim()),
            Direct::Simd,
        )
        .unwrap();
        self.finish(1, rest, verifier, observe)
    }

    fn check(&self, metal: &mut Metal) {
        let n = self.point.len();
        let reference = Prover::reference(&self.circuit, n, &self.tables).unwrap();
        let verifier = Verifier::new(&self.circuit, n, self.sum).unwrap();
        let mut trace = Vec::with_capacity(n);
        let value = self.finish(0, reference, verifier, |_, g| trace.push(g.clone()));
        assert_eq!(trace.len(), n);
        for method in METHODS {
            assert_eq!(self.prove::<true>(metal, method, &trace), value);
        }
    }

    fn block(&self, metal: &mut Metal, method: Method, iterations: usize) -> u128 {
        let start = Instant::now();
        for _ in 0..iterations {
            black_box(black_box(self).prove::<false>(metal, method, &[]));
        }
        start.elapsed().as_nanos()
    }

    fn measure(&self, metal: &mut Metal, shape: &str) {
        let n = self.point.len();
        // Keep counts fixed for all recorded blocks of a fixture and method.
        let counts = METHODS.map(|method| {
            let mut k = 1usize;
            while self.block(metal, method, k) < 2_000_000 {
                k = k.checked_mul(2).unwrap();
            }
            k
        });
        let mut records = Vec::with_capacity(80);
        for repetition in 1..=10 {
            let first_reverse = repetition % 2 == 0;
            for reverse in [first_reverse, !first_reverse] {
                let order = if reverse { "reverse" } else { "forward" };
                for position in 1..=4 {
                    let i = if reverse { 4 - position } else { position - 1 };
                    let method = METHODS[i];
                    let iterations = counts[i];
                    let ns = self.block(metal, method, iterations);
                    records.push((order, repetition, position, method.name(), iterations, ns));
                }
            }
        }
        for (order, rep, pos, method, k, ns) in records {
            println!("{shape}\t{n}\t{order}\t{rep}\t{pos}\t{method}\t{k}\t{ns}");
        }
    }
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let (path, check_only) = match args.as_slice() {
        [path] => (path, false),
        [path, flag] if flag == "--check" => (path, true),
        _ => panic!("usage: hybrid path/to/fold.metal [--check]"),
    };
    let mut metal = Metal::new(path);
    if check_only {
        // A short final threadgroup and a zero-variable CPU continuation.
        let b = |v| B::from_bits(v).unwrap();
        let tiny = [[1u64 << 63, 2], [3, 5], [7, 11]]
            .map(|v| Mle::from_evaluations(v.map(b).to_vec()).unwrap());
        for r in [Q::ZERO, Q::ONE, Q::new(b(2), b(1u64 << 63))] {
            Case::new(&tiny, vec![r]).check(&mut metal);
        }
    }
    if !check_only {
        println!("shape\tvariables\torder\trepetition\tposition\tmethod\titerations\tns");
    }
    let mut cases = 0usize;
    for (shape, k) in [("product", 2), ("cubic", 3)] {
        for n in [8, 12, 16, 18] {
            let mut seed = 0xffc7_451a_8e63_019b;
            let columns: Vec<_> = (0..k)
                .map(|_| {
                    let values = (0..1 << n).map(|_| next(&mut seed)).collect();
                    Mle::from_evaluations(values).unwrap()
                })
                .collect();
            let point = (0..n)
                .map(|_| Q::new(next(&mut seed), next(&mut seed)))
                .collect();
            let case = Case::new(&columns, point);
            case.check(&mut metal);
            cases += 1;
            if !check_only {
                case.measure(&mut metal, shape);
            }
        }
    }
    if check_only {
        println!("ok\t{cases}\t{}", cases * METHODS.len());
    }
}
